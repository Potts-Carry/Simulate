//! Cross-check event calendars against a slow, independent per-second oracle.
use std::collections::{BTreeMap, BTreeSet};

use sim_airspace::{
    AirspaceEnv, Booking, DeferDeparture, Error, EventKind, Fcfs, PadClosure, Phase, Scenario,
    SimInstant, Slot, TickSpan, Vertiport, seconds,
};
use sim_spacetime::{TrialRng, TrialStreamKey};

fn choose(
    port: &Vertiport,
    start: u32,
    length: u32,
    occupied: &BTreeMap<String, BTreeSet<u32>>,
) -> Option<Slot> {
    let free = port
        .pads
        .iter()
        .filter(|pad| {
            occupied
                .get(*pad)
                .is_none_or(|busy| (start..start + length).all(|t| !busy.contains(&t)))
        })
        .min()?;
    Some(Slot {
        pad_id: free.clone(),
        start: seconds(start.into()),
        end: seconds((start + length).into()),
    })
}

// At every possible second, try all ready flights in lexical order and mark
// each occupied second separately. No production interval or grouping code.
fn reference(spec: &Scenario, notices: &[PadClosure]) -> Result<BTreeMap<String, Booking>, Error> {
    let mut occupied: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    for notice in notices {
        let range = notice.start.as_seconds() as u32..notice.end.as_seconds() as u32;
        occupied
            .entry(notice.pad_id.clone())
            .or_default()
            .extend(range);
    }
    let mut result = BTreeMap::new();
    let ports: BTreeMap<_, _> = spec.vertiports.iter().map(|p| (&p.id, p)).collect();
    for time in 0..spec.horizon_s {
        for leg in &spec.flights {
            if result.contains_key(&leg.id) || time < leg.scheduled_s {
                continue;
            }
            let from = ports.get(&leg.origin).ok_or(Error::Replay)?;
            let to = ports.get(&leg.destination).ok_or(Error::Replay)?;
            let Some(departure) = choose(from, time, from.departure_s, &occupied) else {
                continue;
            };
            let Some(arrival) = choose(to, time + leg.duration_s, to.arrival_s, &occupied) else {
                continue;
            };
            for slot in [&departure, &arrival] {
                let range = slot.start.as_seconds() as u32..slot.end.as_seconds() as u32;
                occupied
                    .entry(slot.pad_id.clone())
                    .or_default()
                    .extend(range);
            }
            result.insert(leg.id.clone(), Booking { departure, arrival });
        }
        if spec.flights.len() == result.len() {
            break;
        }
    }
    Ok(result)
}

#[test]
fn multiplexed_calendars_agree_with_exhaustive_dispatch() -> Result<(), Error> {
    for trial in 0..40 {
        let mut rng = TrialRng::from_key(TrialStreamKey::new(914, trial, 7));
        let mut spec = Scenario::ny_nj()?;
        spec.resize_demand(25)?;
        spec.horizon_s = 3600;
        for leg in &mut spec.flights {
            leg.scheduled_s = (rng.next_u64() % 60) as u32;
            leg.duration_s = 45 + (rng.next_u64() % 90) as u32;
        }
        for port in &mut spec.vertiports {
            port.departure_s = 5 + (rng.next_u64() % 30) as u32;
            port.arrival_s = 5 + (rng.next_u64() % 40) as u32;
        }
        spec.flights.reverse();
        let mut env = AirspaceEnv::new(spec)?;
        let mut closures = Vec::new();
        for (i, pad) in ["E1", "J1", "W1", "W1", "L1"].into_iter().enumerate() {
            let start = rng.next_u64() % 140;
            let notice = PadClosure {
                id: format!("N{i}"),
                pad_id: pad.into(),
                announced_at: seconds(0),
                start: seconds(start),
                end: seconds(start + 50),
            };
            env.close_pad(notice.clone())?;
            closures.push(notice);
        }
        let expected = reference(env.scenario(), &closures)?;
        let step = env.advance_to(seconds(env.scenario().horizon_s.into()), &[])?;
        let actual: BTreeMap<_, _> = step
            .events
            .into_iter()
            .filter_map(|e| match e.kind {
                EventKind::Reserved(booking) => Some((e.entity_id, booking)),
                _ => None,
            })
            .collect();
        assert_eq!(expected, actual, "trial {trial}");
        assert_eq!(env.metrics().resource_overlaps, 0);
        assert!(
            env.truth()
                .aircraft
                .iter()
                .all(|a| a.phase == Phase::Arrived)
        );
    }
    Ok(())
}

#[test]
fn reports_count_completed_passengers_and_clip_occupancy_at_the_cutoff() -> Result<(), Error> {
    let mut env = AirspaceEnv::new(Scenario::two_flights()?)?;
    let before = env.metrics();
    assert_eq!(before.mean_wait_s, None);
    assert_eq!(before.pad_utilization, None);
    assert_eq!(before.passenger_backlog, 3);
    env.advance_to(seconds(120), &[])?;
    let middle = env.metrics();
    assert_eq!(middle.passenger_completions, 2);
    assert_eq!(middle.passenger_backlog, 1);
    assert_eq!(middle.mean_wait_s, Some(0.0));
    assert_eq!(middle.pad_utilization, Some(30.0 / 360.0));
    assert_eq!(middle.pad_utilization_by_id.get("D"), Some(&Some(0.0)));
    let final_metrics = env.rollout(&mut Fcfs, None)?;
    assert_eq!(final_metrics.passenger_completions, 3);
    assert_eq!(final_metrics.passenger_backlog, 0);
    assert_eq!(final_metrics.p95_wait_s, Some(60.0));
    assert_eq!(final_metrics.mean_wait_s, Some(20.0));
    assert_eq!(final_metrics.pad_utilization, Some(150.0 / 720.0));
    assert_eq!(
        final_metrics.pad_utilization_by_id.get("D"),
        Some(&Some(0.5))
    );
    Ok(())
}

#[test]
fn a_single_tick_is_preserved_across_announcement_booking_and_replay() -> Result<(), Error> {
    let mut env = AirspaceEnv::new(Scenario::two_flights()?)?;
    let tick = TickSpan::from_ticks(1);
    env.close_pad(PadClosure {
        id: "single".into(),
        pad_id: "D".into(),
        announced_at: SimInstant::START,
        start: seconds(120),
        end: seconds(120).advanced(tick),
    })?;
    let hold = DeferDeparture::new("hold", seconds(0), "B", seconds(60).advanced(tick));
    let result = env.advance_to(seconds(360), &[hold])?;
    let departures: Vec<_> = result
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Departed(_)))
        .map(|e| e.at.seconds_and_subsec_ticks())
        .collect();
    assert_eq!(departures, [(0, 1), (60, 1)]);
    assert_eq!(env.metrics().resource_overlaps, 0);
    let mut log = Vec::new();
    env.export_jsonl(&mut log)?;
    let replay = AirspaceEnv::replay_jsonl(log.as_slice())?;
    assert_eq!(replay.report()?, env.report()?);
    Ok(())
}

#[test]
fn scenario_and_action_permutations_do_not_change_commit_order() -> Result<(), Error> {
    let mut spec = Scenario::ny_nj()?;
    let mut env = AirspaceEnv::new(spec.clone())?;
    spec.flights.reverse();
    spec.vertiports.reverse();
    for p in &mut spec.vertiports {
        p.pads.reverse();
    }
    let mut other = AirspaceEnv::new(spec)?;
    let mut actions = [
        DeferDeparture::new("a", seconds(0), "C", seconds(60)),
        DeferDeparture::new("z", seconds(0), "B", seconds(120)),
    ];
    let first = env.advance_to(seconds(600), &actions)?;
    actions.reverse();
    let second = other.advance_to(seconds(600), &actions)?;
    assert_eq!(first, second);
    assert_eq!(env.report()?, other.report()?);
    Ok(())
}

#[test]
fn malformed_schedules_are_rejected_before_initial_dispatch() -> Result<(), Error> {
    let mut spec = Scenario::two_flights()?;
    spec.flights.last_mut().ok_or(Error::Replay)?.aircraft_id = "T1".into();
    assert!(matches!(AirspaceEnv::new(spec), Err(Error::DuplicateId(_))));
    let mut spec = Scenario::two_flights()?;
    spec.vertiports
        .first_mut()
        .ok_or(Error::Replay)?
        .position
        .lat_deg = f64::INFINITY;
    assert!(matches!(AirspaceEnv::new(spec), Err(Error::NonFinite(_))));
    let mut spec = Scenario::two_flights()?;
    spec.flights.first_mut().ok_or(Error::Replay)?.destination = "unknown".into();
    assert!(matches!(
        AirspaceEnv::new(spec),
        Err(Error::UnknownResource(_))
    ));
    let mut spec = Scenario::two_flights()?;
    spec.schema_version = 999;
    assert!(matches!(AirspaceEnv::new(spec), Err(Error::Schema(999))));
    let mut spec = Scenario::two_flights()?;
    spec.step_ms = 0;
    assert!(matches!(AirspaceEnv::new(spec), Err(Error::Invalid(_))));
    Ok(())
}

/// Rebuild commitments using only the emitted stream, including cancellations.
#[derive(Default)]
struct Ledger {
    plans: BTreeMap<String, Booking>,
    departures: BTreeSet<String>,
    arrivals: BTreeSet<String>,
    releases: BTreeSet<(String, String)>,
    notices: Vec<PadClosure>,
}

impl Ledger {
    fn available(&self, slot: &Slot) -> bool {
        self.notices
            .iter()
            .all(|n| n.pad_id != slot.pad_id || n.start >= slot.end || n.end <= slot.start)
    }

    fn check(&mut self, event: sim_airspace::Event) -> Result<(), Error> {
        let id = event.entity_id;
        match event.kind {
            EventKind::Reserved(b) => {
                assert!(self.available(&b.departure) && self.available(&b.arrival));
                assert!(event.at <= b.departure.start);
                assert!(self.plans.insert(id, b).is_none());
            }
            EventKind::Cancelled(b) => {
                assert!(!self.departures.contains(&id));
                assert_eq!(self.plans.remove(&id), Some(b));
            }
            EventKind::Departed(slot) => {
                let plan = self.plans.get(&id).ok_or(Error::Replay)?;
                assert_eq!(event.at, slot.start);
                assert_eq!(slot, plan.departure);
                assert!(self.available(&slot) && self.available(&plan.arrival));
                assert!(self.departures.insert(id));
            }
            EventKind::Arrived(slot) => {
                assert_eq!(event.at, slot.start);
                assert_eq!(slot, self.plans.get(&id).ok_or(Error::Replay)?.arrival);
                assert!(self.departures.contains(&id));
                assert!(self.arrivals.insert(id));
            }
            EventKind::Released(slot) => {
                assert_eq!(event.at, slot.end);
                let plan = self.plans.get(&id).ok_or(Error::Replay)?;
                assert!(slot == plan.departure || slot == plan.arrival);
                assert!(self.releases.insert((id, slot.pad_id)));
            }
            EventKind::Announced(n) => {
                assert_eq!(event.at, n.announced_at);
                self.notices.push(n);
            }
            EventKind::ClosureStarted(_) | EventKind::ClosureEnded(_) => {}
        }
        Ok(())
    }
}

#[test]
fn repeated_holds_and_midflight_outages_preserve_every_committed_operation() -> Result<(), Error> {
    let mut spec = Scenario::ny_nj()?;
    spec.resize_demand(40)?;
    spec.horizon_s = 3600;
    let mut env = AirspaceEnv::new(spec)?;
    let mut ledger = Ledger::default();
    let pads = ["W1", "E1", "J1", "L1", "J2"];
    for (index, pad) in pads.iter().cycle().take(20).enumerate() {
        let delay = (index % 3) as u64 * 10;
        let at = env.now().seconds_and_subsec_ticks().0;
        let frame = env.close_pad(PadClosure {
            id: format!("outage-{index}"),
            pad_id: (*pad).into(),
            announced_at: seconds(at + delay),
            start: seconds(at + delay + 10),
            end: seconds(at + delay + 95),
        })?;
        let commands = frame
            .candidates
            .iter()
            .take(2)
            .map(|item| {
                let until = item
                    .value
                    .defer_after
                    .advanced(TickSpan::from_seconds_and_subsec_ticks(15, 0));
                DeferDeparture::new(
                    &format!("hold-{index}-{}", item.entity_id),
                    frame.at,
                    &item.entity_id,
                    until,
                )
            })
            .collect::<Vec<_>>();
        for event in env.step(&commands)?.events {
            ledger.check(event)?;
        }
        assert_eq!(env.metrics().resource_overlaps, 0);
    }
    for event in env.advance_to(seconds(3600), &[])?.events {
        ledger.check(event)?;
    }
    assert_eq!(ledger.notices.len(), 20);
    assert_eq!(ledger.plans.len(), 40);
    assert_eq!(ledger.departures.len(), 40);
    assert_eq!(ledger.arrivals, ledger.departures);
    assert_eq!(ledger.releases.len(), 80);
    assert_eq!(env.metrics().resource_overlaps, 0);
    let mut jsonl = Vec::new();
    env.export_jsonl(&mut jsonl)?;
    assert_eq!(
        AirspaceEnv::replay_jsonl(jsonl.as_slice())?.report()?,
        env.report()?
    );
    Ok(())
}
