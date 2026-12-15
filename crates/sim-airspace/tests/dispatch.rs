//! Exact causal fixtures over real dispatch and occupancy events.
use std::collections::BTreeSet;

use sim_airspace::{
    AirspaceEnv, DeferDeparture, Error, EventKind, PadClosure, Scenario, SimInstant, Stage, Step,
    StopReason, seconds,
};

fn closure(announcement: u64, start: u64, end: u64) -> PadClosure {
    PadClosure {
        id: "outage".into(),
        pad_id: "D".into(),
        announced_at: seconds(announcement),
        start: seconds(start),
        end: seconds(end),
    }
}

fn times(result: &Step, id: &str) -> Result<(u64, u64), Error> {
    let mut departures = Vec::new();
    let mut landings = Vec::new();
    for event in result.events.iter().filter(|e| e.entity_id == id) {
        match &event.kind {
            EventKind::Departed(slot) => {
                assert_eq!(event.at, slot.start);
                departures.push(event.at.seconds_and_subsec_ticks());
            }
            EventKind::Arrived(slot) => {
                assert_eq!(event.at, slot.start);
                landings.push(event.at.seconds_and_subsec_ticks());
            }
            _ => {}
        }
    }
    match (departures.as_slice(), landings.as_slice()) {
        ([(departure, 0)], [(arrival, 0)]) => Ok((*departure, *arrival)),
        _ => Err(Error::Invalid(
            "expected one whole-second departure and arrival",
        )),
    }
}

#[test]
fn two_flights_three_independent_futures() -> Result<(), Error> {
    let mut parent = AirspaceEnv::new(Scenario::two_flights()?)?;
    let initial = parent.reset(7)?;
    let snapshot = parent.snapshot()?;
    let mut baseline = AirspaceEnv::fork(&snapshot)?;
    let mut deferred = AirspaceEnv::fork(&snapshot)?;
    let mut closed = AirspaceEnv::fork(&snapshot)?;
    let hold = DeferDeparture::new("hold-A", initial.at, "A", seconds(120));
    let with_notice = closed.close_pad(closure(0, 120, 180))?;
    assert_eq!(with_notice.at, initial.at);
    assert_eq!(with_notice.notices.len(), 1);
    assert_eq!(closed.observe(), with_notice);
    let end = seconds(360);
    let standard = baseline.advance_to(end, &[])?;
    let delay = deferred.advance_to(end, &[hold])?;
    let outage = closed.advance_to(end, &[])?;
    assert_eq!(times(&standard, "A")?, (0, 120));
    assert_eq!(times(&standard, "B")?, (60, 180));
    assert_eq!(times(&delay, "A")?, (120, 240));
    assert_eq!(times(&delay, "B")?, (0, 120));
    assert_eq!(times(&standard, "B")?.1 - times(&delay, "B")?.1, 60);
    assert_eq!(times(&outage, "A")?, (60, 180));
    assert_eq!(times(&outage, "B")?, (120, 240));
    for step in [&standard, &delay, &outage] {
        assert!(step.terminated && !step.truncated);
        assert_eq!(step.reason, Some(StopReason::Complete));
        assert_eq!(
            step.events
                .iter()
                .filter(|e| matches!(e.kind, EventKind::Released(_)))
                .count(),
            4
        );
    }
    assert_eq!(
        delay.outcomes.iter().map(|r| r.stage).collect::<Vec<_>>(),
        [
            Stage::Submitted,
            Stage::Accepted,
            Stage::Effective,
            Stage::Completed
        ]
    );
    assert_eq!(delay.outcomes.last().map(|r| r.at), Some(seconds(120)));
    assert_eq!(parent.observe(), initial);
    assert_eq!(AirspaceEnv::fork(&snapshot)?.observe(), initial);
    assert_eq!(parent.advance_to(end, &[])?, standard);
    assert_eq!(parent.state_digest()?, baseline.state_digest()?);
    assert_ne!(parent.manifest().parent, baseline.manifest().parent);
    assert!(matches!(baseline.step(&[]), Err(Error::Finished)));
    Ok(())
}

#[test]
fn booked_flight_held_but_airborne_one_grandfathered_without_early_warning() -> Result<(), Error> {
    let mut control = AirspaceEnv::new(Scenario::two_flights()?)?;
    let mut branch = AirspaceEnv::fork(&control.snapshot()?)?;
    let notice = closure(60, 120, 240);
    assert_eq!(branch.close_pad(notice)?, control.observe());
    assert_eq!(branch.step(&[])?, control.step(&[])?);
    assert_eq!(branch.event_digest(), control.event_digest());
    let mid = branch.snapshot()?;
    let after = branch.step(&[])?;
    assert_eq!(after.at, seconds(60));
    assert_eq!(after.observation.notices.len(), 1);
    let cancelled: Vec<_> = after
        .events
        .iter()
        .filter_map(|e| matches!(e.kind, EventKind::Cancelled(_)).then_some(e.entity_id.as_str()))
        .collect();
    assert_eq!(cancelled, ["B"]);
    assert_eq!(branch.restore(&mid)?, control.observe());
    assert_eq!(branch.step(&[])?, after);
    let rest = branch.advance_to(seconds(360), &[])?;
    assert_eq!(times(&rest, "B")?, (120, 240));
    assert!(rest.events.iter().any(|e| e.at == seconds(120)
        && e.entity_id == "A"
        && matches!(e.kind, EventKind::Arrived(_))));
    Ok(())
}

#[test]
fn boundary_hold_precedes_takeoff_and_off_grid_announcement_replans() -> Result<(), Error> {
    let mut env = AirspaceEnv::new(Scenario::two_flights()?)?;
    env.advance_to(seconds(60), &[])?;
    let hold = DeferDeparture::new("h", env.now(), "B", seconds(80));
    env.close_pad(closure(70, 200, 255))?;
    let rest = env.advance_to(seconds(360), &[hold])?;
    assert_eq!(times(&rest, "B")?, (135, 255));
    assert!(
        rest.events
            .iter()
            .any(|e| e.at == seconds(70) && matches!(e.kind, EventKind::Announced(_)))
    );
    let seq: BTreeSet<_> = rest
        .events
        .iter()
        .map(|e| e.sequence)
        .chain(rest.outcomes.iter().map(|r| r.sequence))
        .collect();
    assert_eq!(seq.len(), rest.events.len() + rest.outcomes.len());
    Ok(())
}

#[test]
fn invalid_inputs_and_incompatible_restores_are_atomic() -> Result<(), Error> {
    let mut env = AirspaceEnv::new(Scenario::two_flights()?)?;
    let before = env.state_digest()?;
    let hold = |id, target| DeferDeparture::new(id, SimInstant::START, target, seconds(120));
    let a = hold("1", "A");
    assert!(matches!(
        env.step(&[a.clone(), hold("2", "missing")]),
        Err(Error::UnknownResource(_))
    ));
    assert!(matches!(
        env.step(&[a.clone(), hold("1", "B")]),
        Err(Error::DuplicateId(_))
    ));
    assert!(matches!(
        env.step(&[a.clone(), hold("2", "A")]),
        Err(Error::Conflict(_))
    ));
    assert!(matches!(
        env.advance_to(seconds(31), std::slice::from_ref(&a)),
        Err(Error::Boundary)
    ));
    assert!(matches!(
        env.close_pad(closure(0, 30, 30)),
        Err(Error::Invalid(_))
    ));
    let mut missing = closure(0, 1, 2);
    missing.pad_id = "other".into();
    assert!(matches!(
        env.close_pad(missing),
        Err(Error::UnknownResource(_))
    ));
    let other = AirspaceEnv::new(Scenario::ny_nj()?)?.snapshot()?;
    assert!(matches!(
        env.restore(&other),
        Err(Error::IncompatibleSnapshot)
    ));
    assert_eq!(env.state_digest()?, before);
    env.step(std::slice::from_ref(&a))?;
    let advanced = env.state_digest()?;
    assert!(matches!(env.step(&[a]), Err(Error::PastTimestamp)));
    let duplicate = DeferDeparture::new("1", env.now(), "A", seconds(180));
    assert!(matches!(env.step(&[duplicate]), Err(Error::DuplicateId(_))));
    assert_eq!(env.state_digest()?, advanced);
    Ok(())
}

#[test]
fn individual_steps_match_advance_including_reset_and_truncation() -> Result<(), Error> {
    let mut spec = Scenario::two_flights()?;
    spec.horizon_s = 210;
    let mut env = AirspaceEnv::new(spec)?;
    let initial = env.reset(91)?;
    let mut other = AirspaceEnv::fork(&env.snapshot()?)?;
    let notice = closure(60, 180, 240);
    env.close_pad(notice.clone())?;
    other.close_pad(notice)?;
    let hold = DeferDeparture::new("hold", seconds(0), "A", seconds(120));
    let combined = env.advance_to(seconds(360), std::slice::from_ref(&hold))?;
    let mut step = other.step(&[hold])?;
    let mut events = step.events;
    let mut outcomes = step.outcomes;
    while other.reason().is_none() {
        step = other.step(&[])?;
        events.extend(step.events);
        outcomes.extend(step.outcomes);
    }
    assert!(combined.truncated && !combined.terminated);
    assert_eq!(combined.at, seconds(210));
    assert_eq!(combined.observation, other.observe());
    assert_eq!(combined.events, events);
    assert_eq!(combined.outcomes, outcomes);
    assert_eq!(env.state_digest()?, other.state_digest()?);
    assert_eq!(env.reset(91)?, initial);
    assert_eq!(env.manifest().parent, None);
    assert!(env.manifest().interventions.is_empty());
    Ok(())
}

#[test]
fn a_hold_at_the_last_supported_tick_has_no_further_deferrals() -> Result<(), Error> {
    let mut env = AirspaceEnv::new(Scenario::two_flights()?)?;
    let latest = seconds(u32::MAX.into());
    let command = DeferDeparture::new("last", env.now(), "A", latest);
    let next = env.step(&[command])?;
    assert!(
        next.observation
            .candidates
            .iter()
            .all(|r| r.entity_id != "A")
    );
    let before = env.state_digest()?;
    let later = latest.advanced(sim_airspace::TickSpan::from_ticks(1));
    let invalid = DeferDeparture::new("late", env.now(), "A", later);
    assert!(matches!(env.step(&[invalid]), Err(Error::Invalid(_))));
    assert_eq!(env.state_digest()?, before);
    let mut log = Vec::new();
    env.export_jsonl(&mut log)?;
    assert_eq!(
        AirspaceEnv::replay_jsonl(log.as_slice())?.state_digest()?,
        before
    );
    Ok(())
}
