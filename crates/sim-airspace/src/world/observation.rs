use std::collections::BTreeMap;

use glam::DVec3;
use sim_spacetime::{DomainHasher, TrialRng, TrialStreamKey};

use super::{AircraftTruth, AirspaceEnv, LAST_INPUT, Model, Traffic};
use crate::{
    Candidate, Entry, Error, FlightView, Missing, Motion, ObservationFrame, Phase, Scenario,
    SimInstant, Source, TruthFrame, milliseconds,
};

pub(super) fn routes(spec: &Scenario) -> Result<Vec<Vec<DVec3>>, Error> {
    let ports: BTreeMap<_, _> = spec
        .vertiports
        .iter()
        .map(|p| (&p.id, p.position.ecef()))
        .collect();
    let position = |id: &String| {
        ports
            .get(id)
            .copied()
            .ok_or_else(|| Error::UnknownResource(id.clone()))
    };
    spec.flights
        .iter()
        .map(|leg| {
            let mut path = vec![position(&leg.origin)?];
            path.extend(leg.waypoints.iter().map(|p| p.ecef()));
            path.push(position(&leg.destination)?);
            Ok(path)
        })
        .collect()
}

impl Traffic {
    fn motion(&self, path: &[DVec3], at: SimInstant) -> Result<(DVec3, DVec3), Error> {
        if self.phase != Phase::Airborne {
            let point = if self.phase == Phase::Ground {
                path.first()
            } else {
                path.last()
            };
            return Ok((*point.ok_or(Error::Invalid("empty route"))?, DVec3::ZERO));
        }
        let booked = self
            .booking
            .as_ref()
            .ok_or(Error::Invalid("airborne without booking"))?;
        let start = booked.departure.start;
        let duration = booked.arrival.start.duration_since(start);
        let segments = path.len().saturating_sub(1);
        let progress = at.duration_since(start).ticks_u128() * segments as u128;
        let index = (progress / duration.ticks_u128()) as usize;
        let fraction = (progress % duration.ticks_u128()) as f64 / duration.ticks_u128() as f64;
        let a = path
            .get(index)
            .ok_or(Error::Invalid("missing segment start"))?;
        let b = path
            .get(index.wrapping_add(1))
            .ok_or(Error::Invalid("missing segment end"))?;
        let velocity = (*b - *a) * (segments as f64 / duration.as_seconds());
        Ok((a.lerp(*b, fraction), velocity))
    }
}

/// No mutable RNG cursor. Each stream belongs to one absolute measurement,
/// even when unrelated sensors are disabled or other vehicles are added.
fn stream(seed: u64, trial: u64, id: &str, at: SimInstant, process: &[u8]) -> TrialRng {
    let mut hash = DomainHasher::new(b"sim-airspace:measurement:v1");
    hash.write_bytes(process);
    hash.write_bytes(id.as_bytes());
    hash.write_u128(at.ticks_u128());
    let [a, b, c, d, e, f, g, h, ..] = hash.finish().0;
    TrialRng::from_key(TrialStreamKey::new(
        seed,
        trial,
        u64::from_le_bytes([a, b, c, d, e, f, g, h]),
    ))
}

fn absent(id: &str, at: SimInstant, source: Source) -> Entry<Motion> {
    Entry {
        valid: false,
        missing: Missing {
            position: true,
            velocity: true,
        },
        ..Entry::immediate(id, at, source, Motion::default())
    }
}

fn measure(spec: &Scenario, seed: u64, at: SimInstant, truth: &AircraftTruth) -> Entry<Motion> {
    let id = &truth.aircraft_id;
    let dropped = spec.dropout_per_mille > 0
        && stream(seed, spec.trial, id, at, b"dropout").next_f64_unit()
            < f64::from(spec.dropout_per_mille) / 1000.0;
    let mut entry = if dropped {
        absent(id, at, Source::Sensor)
    } else {
        let mut position = truth.position_ecef_m;
        if spec.position_noise_m > 0.0 {
            let mut rng = stream(seed, spec.trial, id, at, b"position");
            for coordinate in &mut position {
                *coordinate += spec.position_noise_m * rng.standard_normal();
            }
        }
        Entry::immediate(
            id,
            at,
            Source::Sensor,
            Motion {
                position_ecef_m: Some(position),
                velocity_ecef_mps: Some(truth.velocity_ecef_mps),
            },
        )
    };
    entry.available_at = at.advanced(milliseconds(spec.delivery_delay_ms));
    entry
}

impl AirspaceEnv {
    fn aircraft(&self) -> Result<Vec<AircraftTruth>, Error> {
        let mut samples = Vec::with_capacity(self.scenario().flights.len());
        for ((leg, state), path) in self.flights().zip(&self.network.routes) {
            let (position, velocity) = state.motion(path, self.now())?;
            samples.push(AircraftTruth {
                aircraft_id: leg.aircraft_id.clone(),
                phase: state.phase,
                position_ecef_m: position.to_array(),
                velocity_ecef_mps: velocity.to_array(),
                episode: None,
            });
        }
        #[cfg(feature = "episode-bridge")]
        if let Some(live) = &self.bridge {
            samples.push(live.truth());
        }
        Ok(samples)
    }

    pub(super) fn sample(&mut self) -> Result<(), Error> {
        let at = self.now();
        let aircraft = self.aircraft()?;
        let batch = aircraft
            .iter()
            .map(|truth| measure(self.scenario(), self.state.seed, at, truth))
            .collect();
        let state = &mut self.state;
        state.pending.push_back(batch);
        while state
            .pending
            .front()
            .and_then(|v| v.first())
            .is_some_and(|r| r.available_at <= at)
        {
            state.delivered = state
                .pending
                .pop_front()
                .ok_or(Error::Invalid("missing report"))?;
        }
        if state.delivered.is_empty() {
            // Only the announced schedule licenses a placeholder. A live
            // background track has no public identity until first delivery.
            state.delivered = self
                .network
                .spec
                .flights
                .iter()
                .map(|a| absent(&a.aircraft_id, at, Source::AwaitingReport))
                .collect();
        }
        state.truth = TruthFrame { at, aircraft };
        Ok(())
    }

    /// Read delivered data. No sampling, event consumption or clock changes.
    #[must_use]
    pub fn observe(&self) -> ObservationFrame {
        let at = self.now();
        let ports = self
            .scenario()
            .vertiports
            .iter()
            .map(|p| Entry::immediate(&p.id, SimInstant::START, Source::Catalog, p.clone()))
            .collect();
        let flights: Vec<_> = self
            .flights()
            .map(|(leg, state)| {
                Entry::immediate(
                    &leg.id,
                    at,
                    Source::Dispatch,
                    FlightView {
                        schedule: leg.clone(),
                        phase: state.phase,
                        ready_at: state.ready_at,
                        reservation: state.booking.clone(),
                    },
                )
            })
            .collect();
        let candidates = flights
            .iter()
            .filter(|f| {
                self.reason().is_none()
                    && f.value.phase == Phase::Ground
                    && f.value.ready_at < LAST_INPUT
            })
            .map(|f| {
                Entry::immediate(
                    &f.entity_id,
                    at,
                    Source::Dispatch,
                    Candidate {
                        defer_after: at.max(f.value.ready_at),
                    },
                )
            })
            .collect();
        let notices = self
            .state
            .notices
            .values()
            .filter(|n| n.announced_at <= at)
            .map(|n| Entry::immediate(&n.id, n.announced_at, Source::Notice, n.clone()))
            .collect();
        ObservationFrame {
            at,
            model: Model::description(self.state.delivered.len() > self.scenario().flights.len()),
            ports,
            flights,
            notices,
            candidates,
            motion: self.state.delivered.clone(),
        }
    }
}
