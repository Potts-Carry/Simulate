//! Boundary-phase recovery and the separation of provenance from simulation state.

use sim_airspace::{
    AirspaceEnv, DeferDeparture, Error, Fcfs, PadClosure, RolloutDataset, Scenario, WindowConfig,
    seconds,
};

fn before_dispatch() -> Result<AirspaceEnv, Error> {
    let mut parent = AirspaceEnv::new(Scenario::two_flights()?)?;
    parent.reset(42)?;
    parent.close_pad(PadClosure {
        id: "announced".into(),
        pad_id: "P2".into(),
        announced_at: seconds(0),
        start: seconds(0),
        end: seconds(60),
    })?;
    let mut child = AirspaceEnv::fork(&parent.snapshot()?)?;
    child.close_pad(PadClosure {
        id: "later".into(),
        pad_id: "D".into(),
        announced_at: seconds(0),
        start: seconds(180),
        end: seconds(240),
    })?;
    Ok(child)
}

#[test]
fn publication_precedes_the_decision_and_cannot_smuggle_truth_into_the_frame() -> Result<(), Error>
{
    let mut world = before_dispatch()?;
    let step = world.step(&[])?;
    let mut log = Vec::new();
    world.export_jsonl(&mut log)?;
    let log = String::from_utf8(log).map_err(|_| Error::Replay)?;
    let rows = log
        .lines()
        .map(serde_json::from_str::<serde_json::Value>)
        .collect::<Result<Vec<_>, _>>()?;
    let streams = rows
        .iter()
        .filter_map(|r| r.get("stream")?.as_str())
        .take(9)
        .collect::<Vec<_>>();
    assert_eq!(
        streams,
        [
            "header",
            "exogenous",
            "event",
            "event",
            "exogenous",
            "event",
            "observation",
            "truth",
            "submitted"
        ]
    );
    let events = rows
        .iter()
        .filter(|r| r.get("stream").and_then(|s| s.as_str()) == Some("event"))
        .filter_map(|r| r.get("data").cloned())
        .map(serde_json::from_value::<sim_airspace::Event>)
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(events, step.events);
    assert_eq!(
        AirspaceEnv::replay_jsonl(log.as_bytes())?.report()?,
        world.report()?
    );
    let changed = log.replacen("\"motion\":[", "\"truth\":[],\"motion\":[", 1);
    assert_ne!(log, changed);
    assert!(matches!(
        AirspaceEnv::replay_jsonl(changed.as_bytes()),
        Err(Error::Json(_))
    ));
    Ok(())
}

#[test]
fn replay_mid_injection_and_pending_hold_preserves_every_future_event() -> Result<(), Error> {
    let mut original = before_dispatch()?;
    let mut log = Vec::new();
    original.export_jsonl(&mut log)?;
    let mut resumed = AirspaceEnv::replay_jsonl(log.as_slice())?;
    assert_eq!(resumed.manifest(), original.manifest());
    let actions = [DeferDeparture::new("hold", seconds(0), "A", seconds(120))];
    let step = original.step(&actions)?;
    assert_eq!(resumed.step(&actions)?, step);
    let checkpoint = resumed.snapshot()?;
    let mut child = AirspaceEnv::fork(&checkpoint)?;
    let later = original.advance_to(seconds(360), &[])?;
    assert_eq!(child.advance_to(seconds(360), &[])?, later);
    let finished = child.snapshot()?;
    child.reset(55)?;
    child.restore(&finished)?;
    assert!(matches!(child.step(&[]), Err(Error::Finished)));
    assert_eq!(child.state_digest()?, original.state_digest()?);
    assert_ne!(child.manifest().parent, original.manifest().parent);
    child.restore(&checkpoint)?;
    assert_eq!(child.advance_to(seconds(360), &[])?, later);
    Ok(())
}

#[test]
fn tampering_with_the_declared_parent_fails_even_if_outputs_match() -> Result<(), Error> {
    let mut child = before_dispatch()?;
    child.rollout(&mut Fcfs, None)?;
    let mut log = Vec::new();
    child.export_jsonl(&mut log)?;
    let text = String::from_utf8(log).map_err(|_| Error::Replay)?;
    let digest = child
        .manifest()
        .parent
        .ok_or(Error::Replay)?
        .snapshot_digest;
    let changed = text.replacen(&digest, &"0".repeat(64), 1);
    assert_ne!(text, changed);
    assert!(matches!(
        AirspaceEnv::replay_jsonl(changed.as_bytes()),
        Err(Error::Replay)
    ));
    Ok(())
}

#[test]
fn branch_replay_after_reset_does_not_splice_old_motion_or_deliveries() -> Result<(), Error> {
    let mut spec = Scenario::ny_nj()?;
    spec.delivery_delay_ms = 75_000;
    spec.trial = 28;
    let mut old = AirspaceEnv::new(spec.clone())?;
    old.reset(23)?;
    old.advance_to(seconds(90), &[])?;
    let mut branch = AirspaceEnv::fork(&old.snapshot()?)?;
    branch.advance_to(seconds(150), &[])?;
    let mut clean = AirspaceEnv::new(spec)?;
    assert_eq!(branch.reset(17)?, clean.reset(17)?);
    assert_eq!(
        branch.advance_to(seconds(180), &[])?,
        clean.advance_to(seconds(180), &[])?
    );
    assert_eq!(branch.report()?, clean.report()?);
    let config = WindowConfig {
        history_s: 120,
        horizons_s: vec![30, 60],
    };
    let samples = RolloutDataset::new(&branch, config.clone())?;
    let reference = RolloutDataset::new(&clean, config)?;
    let mut actual = Vec::new();
    let mut expected = Vec::new();
    samples.export_jsonl(&mut actual)?;
    reference.export_jsonl(&mut expected)?;
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn announced_forecast_is_distinct_from_future_operations_when_the_run_ends_early()
-> Result<(), Error> {
    let mut spec = Scenario::two_flights()?;
    spec.horizon_s = 60;
    let mut env = AirspaceEnv::new(spec)?;
    let end = env.advance_to(seconds(60), &[])?;
    assert!(end.truncated);
    let planned = end.observation.flights.last().ok_or(Error::Replay)?;
    assert!(
        planned
            .value
            .reservation
            .as_ref()
            .is_some_and(|b| b.departure.start == end.at)
    );
    let report = env.report()?;
    let held = report.flights.get("B").ok_or(Error::Replay)?;
    assert!(held.departure.is_none() && held.arrival.is_none());
    assert_eq!(report.metrics.passenger_backlog, 3);
    assert_eq!(report.metrics.passenger_legs.airborne, 1);
    assert_eq!(report.metrics.passenger_legs.waiting, 1);
    assert!(report.metrics.mean_wait_s.is_none());
    Ok(())
}
