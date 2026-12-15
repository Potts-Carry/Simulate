//! End-to-end policy boundaries, replay and dataset integrity.
use sim_airspace::{
    AirspaceEnv, BatchJob, DeferDeparture, Error, Fcfs, ObservationFrame, PadClosure,
    RolloutDataset, Scenario, Source, Transition, WindowConfig, run_batch, seconds,
};

fn hold(frame: &ObservationFrame) -> Result<Vec<DeferDeparture>, Error> {
    Ok(if frame.at == seconds(0) {
        vec![DeferDeparture::new("A-120", frame.at, "A", seconds(120))]
    } else {
        Vec::new()
    })
}

fn notice() -> PadClosure {
    PadClosure {
        id: "work".into(),
        pad_id: "D".into(),
        announced_at: seconds(60),
        start: seconds(180),
        end: seconds(240),
    }
}

#[test]
fn policies_and_failed_or_reordered_batch_peers_cannot_change_another_job() -> Result<(), Error> {
    let mut world = AirspaceEnv::new(Scenario::ny_nj()?)?;
    world.reset(904)?;
    let saved = world.snapshot()?;
    let jobs = || {
        [
            ("reference".into(), BatchJob::new(saved.clone(), Fcfs)),
            ("hold".into(), BatchJob::new(saved.clone(), hold)),
            (
                "broken".into(),
                BatchJob::new(saved.clone(), |_: &ObservationFrame| {
                    Err(Error::Policy("an intentional failure".into()))
                }),
            ),
        ]
    };
    let mut first = run_batch(jobs());
    let mut second = run_batch(jobs().into_iter().rev());
    let mut single = run_batch([("only".into(), BatchJob::new(saved, hold))]);
    let solo = single.remove("only").ok_or(Error::Replay)??;
    assert!(matches!(
        first.remove("broken"),
        Some(Err(Error::Policy(_)))
    ));
    for id in ["reference", "hold"] {
        let result = first.remove(id).ok_or(Error::Replay)??;
        let other = second.remove(id).ok_or(Error::Replay)??;
        assert_eq!(result.report()?, other.report()?);
        if id == "hold" {
            assert_eq!(solo.report()?, result.report()?);
        } else {
            assert_ne!(solo.event_digest(), result.event_digest());
        }
    }
    assert_eq!(world.now(), seconds(0));
    Ok(())
}

#[test]
fn failed_recorders_do_not_interrupt_neighboring_summaries_or_streams() -> Result<(), Error> {
    let world = AirspaceEnv::new(Scenario::ny_nj()?)?;
    let saved = world.snapshot()?;
    let mut recorded = Vec::new();
    let mut sink = |row: Transition<'_>| {
        recorded.push(row.truth.at);
        Ok(())
    };
    let mut failed = |_: Transition<'_>| Err(Error::Invalid("recorder failed"));
    let mut results = run_batch([
        (
            "bad".into(),
            BatchJob::new(saved.clone(), hold).with_sink(&mut failed),
        ),
        ("summary".into(), BatchJob::new(saved.clone(), hold)),
        (
            "stream".into(),
            BatchJob::new(saved, hold).with_sink(&mut sink),
        ),
    ]);
    let summary = results.remove("summary").ok_or(Error::Replay)??;
    let streamed = results.remove("stream").ok_or(Error::Replay)??;
    assert!(matches!(
        results.remove("bad"),
        Some(Err(Error::Invalid(_)))
    ));
    assert_eq!(summary.report()?, streamed.report()?);
    assert_eq!(recorded.last(), Some(&summary.now()));
    assert_eq!(recorded.len(), 20);
    Ok(())
}

#[test]
fn delayed_reports_preserve_missingness_and_absolute_time_across_restore() -> Result<(), Error> {
    let mut spec = Scenario::two_flights()?;
    spec.delivery_delay_ms = 45_001;
    let mut env = AirspaceEnv::new(spec.clone())?;
    let start = env.truth().clone();
    let first = env.step(&[])?;
    for item in first.observation.motion {
        assert_eq!(item.source, Source::AwaitingReport);
        assert!(!item.valid && item.missing.position && item.missing.velocity);
        assert!(item.value.position_ecef_m.is_none());
    }
    let truth30 = env.truth().clone();
    let mid = env.snapshot()?;
    let second = env.step(&[])?;
    let report = second.observation.motion.first().ok_or(Error::Replay)?;
    assert!(report.valid && !report.missing.position && !report.missing.velocity);
    assert_eq!(report.observed_at, seconds(0));
    assert_eq!(
        report.available_at.seconds_and_subsec_ticks(),
        (45, 46_080_000)
    );
    assert_eq!(
        report.value.position_ecef_m,
        start.aircraft.first().map(|a| a.position_ecef_m)
    );
    let third = env.step(&[])?;
    let report = third.observation.motion.first().ok_or(Error::Replay)?;
    assert_eq!(report.observed_at, seconds(30));
    assert_eq!(
        report.value.velocity_ecef_mps,
        truth30.aircraft.first().map(|a| a.velocity_ecef_mps)
    );
    assert_ne!(
        report.value.position_ecef_m,
        start.aircraft.first().map(|a| a.position_ecef_m)
    );
    env.restore(&mid)?;
    assert_eq!(env.step(&[])?, second);
    assert_eq!(env.step(&[])?, third);
    spec.dropout_per_mille = 1000;
    let mut dropped = AirspaceEnv::new(spec)?;
    let dropped = dropped.advance_to(seconds(60), &[])?;
    assert!(dropped.observation.motion.iter().all(|r| {
        !r.valid
            && r.missing.position
            && r.source == Source::Sensor
            && r.value.velocity_ecef_mps.is_none()
            && r.observed_at == seconds(0)
    }));
    Ok(())
}

#[test]
fn paired_exogenous_draws_do_not_depend_on_call_order_or_other_aircraft() -> Result<(), Error> {
    let mut spec = Scenario::two_flights()?;
    spec.position_noise_m = 3.0;
    let mut control = AirspaceEnv::new(spec.clone())?;
    let initial = control.reset(9182)?;
    let mut held = AirspaceEnv::fork(&control.snapshot()?)?;
    let mut extra = spec.flights.first().ok_or(Error::Replay)?.clone();
    extra.id = "0".into();
    extra.aircraft_id = "noise-source".into();
    extra.scheduled_s = 350;
    spec.flights.push(extra);
    let mut larger = AirspaceEnv::new(spec)?;
    larger.reset(9182)?;
    let noop = control.observe();
    assert_eq!(noop, initial);
    let more = larger.step(&[])?.observation;
    let held_sample = held.step(&hold(&noop)?)?.observation;
    let base = control.step(&[])?.observation;
    assert_eq!(
        more.motion.into_iter().skip(1).collect::<Vec<_>>(),
        base.motion
    );
    for (a, b) in base.motion.iter().zip(&held_sample.motion) {
        let error = |world: &AirspaceEnv, record: &sim_airspace::Entry<sim_airspace::Motion>| {
            let truth = world
                .truth()
                .aircraft
                .iter()
                .find(|r| r.aircraft_id == record.entity_id)?;
            let position = record.value.position_ecef_m?;
            Some(glam::DVec3::from(position) - glam::DVec3::from(truth.position_ecef_m))
        };
        let first = error(&control, a).ok_or(Error::Replay)?;
        let second = error(&held, b).ok_or(Error::Replay)?;
        assert!(first.length() > 0.0);
        assert!(first.distance(second) < 2e-9);
    }
    assert_ne!(control.reset(9183)?.motion, initial.motion);
    Ok(())
}

#[test]
fn streaming_and_summary_modes_match_and_jsonl_rejects_tampering() -> Result<(), Error> {
    let mut baseline = AirspaceEnv::new(Scenario::ny_nj()?)?;
    let mut logged = AirspaceEnv::fork(&baseline.snapshot()?)?;
    let mut instants = Vec::new();
    let mut sink = |record: Transition<'_>| {
        assert_eq!(record.step.at, record.truth.at);
        assert!(record.before.at < record.step.at);
        instants.push(record.before.at);
        Ok(())
    };
    assert_eq!(
        logged.rollout(&mut hold, Some(&mut sink))?,
        baseline.rollout(&mut hold, None)?
    );
    assert!(instants.len() > 1);
    assert_eq!(logged.state_digest()?, baseline.state_digest()?);
    let mut log = Vec::new();
    logged.export_jsonl(&mut log)?;
    let replay = AirspaceEnv::replay_jsonl(log.as_slice())?;
    assert_eq!(logged.report()?, replay.report()?);
    let mut again = Vec::new();
    replay.export_jsonl(&mut again)?;
    assert_eq!(log, again);
    let text = String::from_utf8(log).map_err(|_| Error::Replay)?;
    let changed = text.replacen("\"valid\":true", "\"valid\":false", 1);
    assert_ne!(changed, text);
    assert!(matches!(
        AirspaceEnv::replay_jsonl(changed.as_bytes()),
        Err(Error::Replay)
    ));
    assert!(
        AirspaceEnv::replay_jsonl(text.lines().next().ok_or(Error::Replay)?.as_bytes()).is_err()
    );
    Ok(())
}

#[test]
fn windows_keep_prefixes_together_and_do_not_leak_actions_or_unannounced_notices()
-> Result<(), Error> {
    let mut world = AirspaceEnv::new(Scenario::two_flights()?)?;
    world.close_pad(notice())?;
    world.step(&[])?;
    let mut child = AirspaceEnv::fork(&world.snapshot()?)?;
    let hold_b = DeferDeparture::new("B-hold", child.now(), "B", seconds(150));
    child.advance_to(seconds(360), std::slice::from_ref(&hold_b))?;
    world.rollout(&mut Fcfs, None)?;
    let config = WindowConfig {
        history_s: 60,
        horizons_s: vec![30, 90],
    };
    let branch = RolloutDataset::new(&child, config.clone())?;
    let parent = RolloutDataset::new(&world, config.clone())?;
    assert_eq!(branch.split_group_key(), parent.split_group_key());
    let sample = branch.window(1).ok_or(Error::Replay)?;
    let original = parent.window(1).ok_or(Error::Replay)?;
    assert_eq!(sample.history, original.history);
    assert_eq!(sample.candidates, original.candidates);
    assert_eq!(sample.recorded_actions, [hold_b]);
    assert!(original.recorded_actions.is_empty());
    assert_eq!(sample.at, seconds(30));
    assert!(!sample.history_complete);
    assert!(
        sample
            .history
            .iter()
            .all(|f| f.at <= sample.at && f.notices.is_empty())
    );
    assert!(
        sample
            .targets
            .iter()
            .all(|t| t.valid && t.truth.is_some_and(|r| r.at == t.at))
    );
    let later = branch.window(3).ok_or(Error::Replay)?;
    assert!(later.history_complete);
    assert_eq!(later.history_start, seconds(30));
    assert_eq!(
        later.history.iter().map(|f| f.at).collect::<Vec<_>>(),
        [seconds(30), seconds(60), seconds(90)]
    );
    assert!(later.history.last().is_some_and(|f| f.notices.len() == 1));
    let tail = branch.window(branch.len() - 1).ok_or(Error::Replay)?;
    assert!(tail.targets.first().is_some_and(|t| t.valid));
    assert!(
        tail.targets
            .last()
            .is_some_and(|t| !t.valid && t.truth.is_none())
    );
    let mut log = Vec::new();
    child.export_jsonl(&mut log)?;
    let mut replay = AirspaceEnv::replay_jsonl(log.as_slice())?;
    assert_eq!(replay.report()?, child.report()?);
    replay.reset(19)?;
    let fresh = RolloutDataset::new(&replay, config)?;
    assert!(fresh.is_empty());
    assert_ne!(fresh.split_group_key(), branch.split_group_key());
    Ok(())
}

#[test]
fn history_uses_the_route_stands_and_outgoing_velocity_at_waypoints() -> Result<(), Error> {
    use glam::DVec3;
    use sim_geo::{Geodetic, geodetic_to_ecef};

    let spec = Scenario::two_flights()?;
    let leg = spec.flights.first().ok_or(Error::Replay)?;
    let position = |p: sim_airspace::Point| {
        geodetic_to_ecef(&Geodetic::from_degrees(p.lat_deg, p.lon_deg, p.height_m))
    };
    let port = |id: &str| {
        let port = spec.vertiports.iter().find(|v| v.id == id)?;
        Some(position(port.position))
    };
    let origin = port(&leg.origin).ok_or(Error::Replay)?;
    let waypoint = position(*leg.waypoints.first().ok_or(Error::Replay)?);
    let destination = port(&leg.destination).ok_or(Error::Replay)?;
    let first = (waypoint - origin) / 60.0;
    let second = (destination - waypoint) / 60.0;
    let expected = [
        (origin, DVec3::ZERO),
        (origin + 30.0 * first, first),
        (waypoint, second),
        (waypoint + 30.0 * second, second),
        (destination, DVec3::ZERO),
        (destination, DVec3::ZERO),
    ];
    let mut world = AirspaceEnv::new(spec)?;
    world.advance_to(seconds(180), &[])?;
    let dataset = RolloutDataset::new(
        &world,
        WindowConfig {
            history_s: 150,
            horizons_s: vec![30],
        },
    )?;
    let sample = dataset.window(5).ok_or(Error::Replay)?;
    assert_eq!(sample.history.len(), expected.len());
    for (index, (frame, (p, v))) in sample.history.iter().zip(expected).enumerate() {
        let row = frame.motion.first().ok_or(Error::Replay)?;
        assert_eq!(row.entity_id, "T1");
        assert_eq!(row.observed_at, seconds(index as u64 * 30));
        assert_eq!(row.available_at, frame.at);
        assert!(row.valid && !row.missing.position && !row.missing.velocity);
        let measured_p = DVec3::from(row.value.position_ecef_m.ok_or(Error::Replay)?);
        let measured_v = DVec3::from(row.value.velocity_ecef_mps.ok_or(Error::Replay)?);
        assert!(p.distance(measured_p) < 1e-8);
        assert!(v.distance(measured_v) < 1e-10);
    }
    Ok(())
}

#[test]
fn exact_boundary_delivery_on_a_subsecond_grid_and_trailing_horizons() -> Result<(), Error> {
    let mut spec = Scenario::two_flights()?;
    spec.step_ms = 250;
    spec.delivery_delay_ms = 250;
    spec.horizon_s = 2;
    let mut world = AirspaceEnv::new(spec)?;
    world.rollout(&mut Fcfs, None)?;
    let data = RolloutDataset::new(
        &world,
        WindowConfig {
            history_s: 1,
            horizons_s: vec![1, 2],
        },
    )?;
    assert_eq!(data.len(), 8);
    let sample = data.window(4).ok_or(Error::Replay)?;
    assert!(sample.history_complete);
    assert_eq!(sample.history.len(), 5);
    for pair in sample.history.windows(2) {
        let [previous, frame] = pair else {
            return Err(Error::Replay);
        };
        for report in &frame.motion {
            assert_eq!(report.observed_at, previous.at);
            assert_eq!(report.available_at, frame.at);
        }
    }
    assert!(
        sample
            .targets
            .first()
            .is_some_and(|t| t.valid && t.at == seconds(2))
    );
    assert!(
        sample
            .targets
            .last()
            .is_some_and(|t| !t.valid && t.at == seconds(3))
    );
    let mut log = Vec::new();
    world.export_jsonl(&mut log)?;
    let replay = AirspaceEnv::replay_jsonl(log.as_slice())?;
    assert_eq!(world.report()?, replay.report()?);
    Ok(())
}
