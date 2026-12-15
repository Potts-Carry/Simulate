use std::collections::BTreeSet;

use serde::Serialize;
use sim_spacetime::{DomainHasher, sim_instant_serde};

use super::{AirspaceEnv, Injection, Input, LAST_INPUT, State, Traffic, schedule};
use crate::{
    DeferDeparture, Error, Event, EventKind, Execution, PadClosure, Phase, Scenario, SimInstant,
    Stage,
};

/// Derived order is the tie-break rule, followed by lexical id within each
/// variant. A takeoff exactly at a boundary waits for that decision.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
enum Due {
    ReleaseOrigin(String),
    ReleaseDestination(String),
    Land(String),
    HoldElapsed(String),
    Announce(String),
    ClosureEnd(String),
    ClosureStart(String),
    Depart(String),
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct Scheduled {
    #[serde(with = "sim_instant_serde")]
    at: SimInstant,
    due: Due,
}

impl AirspaceEnv {
    pub(super) fn validate_notice(&self, notice: &PadClosure) -> Result<(), Error> {
        if notice.announced_at < self.now() {
            return Err(Error::PastTimestamp);
        }
        if notice.id.trim().is_empty()
            || notice.start < notice.announced_at
            || notice.end <= notice.start
            || notice.end > LAST_INPUT
        {
            return Err(Error::Invalid(
                "notice needs an id and an announced, positive interval",
            ));
        }
        if self.state.notices.contains_key(&notice.id) {
            return Err(Error::DuplicateId(notice.id.clone()));
        }
        if !self
            .scenario()
            .vertiports
            .iter()
            .any(|port| port.pads.contains(&notice.pad_id))
        {
            return Err(Error::UnknownResource(notice.pad_id.clone()));
        }
        Ok(())
    }
}

impl State {
    pub(super) fn validate(&self, actions: &[DeferDeparture]) -> Result<(), Error> {
        let mut ids = BTreeSet::new();
        let mut flights = BTreeSet::new();
        for action in actions {
            if action.at < self.now || action.until < self.now {
                return Err(Error::PastTimestamp);
            }
            if action.at != self.now {
                return Err(Error::Boundary);
            }
            if action.id.trim().is_empty() || action.until > LAST_INPUT {
                return Err(Error::Invalid(
                    "empty action id or hold outside supported range",
                ));
            }
            if self.action_ids.contains(&action.id) || !ids.insert(&action.id) {
                return Err(Error::DuplicateId(action.id.clone()));
            }
            let state = self.flight(&action.flight_id)?;
            if !flights.insert(&action.flight_id)
                || state.phase != Phase::Ground
                || action.until <= state.ready_at.max(self.now)
            {
                return Err(Error::Conflict(action.flight_id.clone()));
            }
        }
        Ok(())
    }

    pub(super) fn accept(&mut self, actions: &[DeferDeparture]) -> Result<(), Error> {
        if actions.is_empty() {
            return Ok(());
        }
        let mut actions = actions.to_vec();
        actions.sort_by(|a, b| a.id.cmp(&b.id));
        for stage in [Stage::Submitted, Stage::Accepted, Stage::Effective] {
            for action in &actions {
                self.execute(self.now, &action.id, stage)?;
            }
        }
        for action in &actions {
            self.action_ids.insert(action.id.clone());
            self.flight_mut(&action.flight_id)?.ready_at = action.until;
            self.queue(action.until, Due::HoldElapsed(action.id.clone()));
        }
        self.inputs.push(Input::Actions(actions));
        self.invalidate(self.now)
    }

    pub(super) fn inject(&mut self, now: SimInstant, closure: PadClosure) -> Result<(), Error> {
        self.queue(closure.announced_at, Due::Announce(closure.id.clone()));
        self.notices.insert(closure.id.clone(), closure.clone());
        self.inputs.push(Input::Exogenous(Injection {
            injected_at: now,
            closure,
        }));
        self.process_due(now)
    }

    fn queue(&mut self, at: SimInstant, due: Due) {
        self.agenda.insert(Scheduled { at, due });
    }

    fn flight(&self, id: &str) -> Result<&Traffic, Error> {
        self.traffic
            .get(id)
            .ok_or_else(|| Error::UnknownResource(id.into()))
    }

    fn flight_mut(&mut self, id: &str) -> Result<&mut Traffic, Error> {
        self.traffic
            .get_mut(id)
            .ok_or_else(|| Error::UnknownResource(id.into()))
    }

    fn notice(&self, id: &str) -> Result<&PadClosure, Error> {
        self.notices
            .get(id)
            .ok_or_else(|| Error::UnknownResource(id.into()))
    }

    fn next_sequence(&mut self) -> u64 {
        self.sequence = self.sequence.wrapping_add(1);
        self.sequence
    }

    fn hash_record(&mut self, record: &impl Serialize) -> Result<(), Error> {
        let mut hash = DomainHasher::new(b"sim-airspace:record:v1");
        hash.write_hash(self.event_digest);
        hash.write_bytes(&serde_json::to_vec(record)?);
        self.event_digest = hash.finish();
        Ok(())
    }

    fn emit(&mut self, at: SimInstant, entity_id: String, kind: EventKind) -> Result<(), Error> {
        let event = Event {
            sequence: self.next_sequence(),
            at,
            entity_id,
            kind,
        };
        self.hash_record(&event)?;
        self.events.push(event);
        Ok(())
    }

    fn execute(&mut self, at: SimInstant, id: &str, stage: Stage) -> Result<(), Error> {
        let record = Execution {
            sequence: self.next_sequence(),
            action_id: id.into(),
            at,
            stage,
        };
        self.hash_record(&record)?;
        self.outcomes.push(record);
        Ok(())
    }

    /// After new information, retain every airborne/landed commitment and
    /// re-run FCFS for all stand occupants. Never divert an aircraft in flight.
    fn invalidate(&mut self, at: SimInstant) -> Result<(), Error> {
        if self.dirty {
            return Ok(());
        }
        self.dirty = true;
        let mut cancelled = Vec::new();
        for (id, flight) in &mut self.traffic {
            if flight.phase == Phase::Ground
                && let Some(booking) = flight.booking.take()
            {
                self.agenda.remove(&Scheduled {
                    at: booking.departure.start,
                    due: Due::Depart(id.clone()),
                });
                cancelled.push((id.clone(), booking));
            }
        }
        for (id, booking) in cancelled {
            self.emit(at, id, EventKind::Cancelled(booking))?;
        }
        Ok(())
    }

    fn schedule(&mut self, spec: &Scenario, at: SimInstant) -> Result<(), Error> {
        let announced = self.notices.values().filter(|n| n.announced_at <= at);
        for (id, booking) in schedule::plan(spec, &self.traffic, announced, at)? {
            self.queue(booking.departure.start, Due::Depart(id.clone()));
            self.flight_mut(&id)?.booking = Some(booking.clone());
            self.emit(at, id, EventKind::Reserved(booking))?;
        }
        self.dirty = false;
        Ok(())
    }

    /// All non-departure events through the right boundary are processed.
    /// Interior announcements trigger immediate replanning before takeoff.
    pub(super) fn advance(&mut self, spec: &Scenario, end: SimInstant) -> Result<(), Error> {
        let mut at = self.now;
        loop {
            if self.dirty {
                self.schedule(spec, at)?;
            }
            while let Some(Scheduled {
                at: time,
                due: Due::Depart(id),
            }) = self.agenda.first()
            {
                if *time != at {
                    break;
                }
                let id = id.clone();
                self.agenda.pop_first();
                self.depart(at, id)?;
            }
            let Some(next) = self.agenda.first() else {
                break;
            };
            if next.at > end {
                break;
            }
            at = next.at;
            self.process_due(at)?;
            if at == end {
                break;
            }
        }
        Ok(())
    }

    fn depart(&mut self, at: SimInstant, id: String) -> Result<(), Error> {
        let flight = self.flight_mut(&id)?;
        let booking = flight
            .booking
            .clone()
            .ok_or(Error::Invalid("unbooked takeoff"))?;
        flight.phase = Phase::Airborne;
        self.airborne = self.airborne.wrapping_add(1);
        self.peak = self.peak.max(self.airborne);
        self.occupied = self.occupied.wrapping_add(1);
        self.queue(booking.departure.end, Due::ReleaseOrigin(id.clone()));
        self.queue(booking.arrival.start, Due::Land(id.clone()));
        self.emit(at, id, EventKind::Departed(booking.departure))
    }

    fn process_due(&mut self, at: SimInstant) -> Result<(), Error> {
        while self
            .agenda
            .first()
            .is_some_and(|s| s.at == at && !matches!(s.due, Due::Depart(_)))
        {
            let Some(Scheduled { due, .. }) = self.agenda.pop_first() else {
                break;
            };
            match due {
                Due::Announce(id) => self.announce(at, id)?,
                Due::ClosureStart(id) => {
                    let pad = self.notice(&id)?.pad_id.clone();
                    self.emit(at, id, EventKind::ClosureStarted(pad))?;
                }
                Due::ClosureEnd(id) => {
                    let pad = self.notice(&id)?.pad_id.clone();
                    self.emit(at, id, EventKind::ClosureEnded(pad))?;
                }
                Due::ReleaseOrigin(ref id) | Due::ReleaseDestination(ref id) => {
                    let booking = self
                        .flight(id)?
                        .booking
                        .as_ref()
                        .ok_or(Error::Invalid("unbooked release"))?;
                    let slot = if matches!(due, Due::ReleaseOrigin(_)) {
                        booking.departure.clone()
                    } else {
                        booking.arrival.clone()
                    };
                    self.occupied -= 1;
                    self.emit(at, id.clone(), EventKind::Released(slot))?;
                }
                Due::Land(id) => {
                    let flight = self.flight_mut(&id)?;
                    flight.phase = Phase::Arrived;
                    let slot = flight
                        .booking
                        .as_ref()
                        .ok_or(Error::Invalid("unbooked landing"))?
                        .arrival
                        .clone();
                    self.airborne -= 1;
                    self.landed = self.landed.wrapping_add(1);
                    self.occupied = self.occupied.wrapping_add(1);
                    self.queue(slot.end, Due::ReleaseDestination(id.clone()));
                    self.emit(at, id, EventKind::Arrived(slot))?;
                }
                Due::HoldElapsed(id) => self.execute(at, &id, Stage::Completed)?,
                Due::Depart(_) => return Err(Error::Invalid("departure before dispatch")),
            }
        }
        Ok(())
    }

    fn announce(&mut self, at: SimInstant, id: String) -> Result<(), Error> {
        let notice = self.notice(&id)?.clone();
        self.queue(notice.start, Due::ClosureStart(id.clone()));
        self.queue(notice.end, Due::ClosureEnd(id.clone()));
        let affected = self.traffic.values().any(|flight| {
            flight.phase == Phase::Ground
                && flight.booking.as_ref().is_some_and(|b| {
                    [&b.departure, &b.arrival].iter().any(|slot| {
                        slot.pad_id == notice.pad_id
                            && slot.start < notice.end
                            && notice.start < slot.end
                    })
                })
        });
        self.emit(at, id, EventKind::Announced(notice))?;
        if affected {
            self.invalidate(at)?;
        }
        Ok(())
    }
}
