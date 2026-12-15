use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use glam::DVec3;
use serde::{Deserialize, Serialize};
use sim_spacetime::{ContentHash, DomainHasher, SimEpoch, sim_instant_serde};

use crate::{
    AircraftTruth, Booking, DeferDeparture, Entry, Error, Event, Execution, Flight, Model, Motion,
    ObservationFrame, PadClosure, Phase, Scenario, SimInstant, Step, StopReason, TruthFrame,
    seconds,
};

#[cfg(feature = "episode-bridge")]
mod bridge;
mod dispatch;
mod history;
mod metrics;
mod observation;
mod recovery;
mod schedule;

pub use history::{RolloutDataset, Target, Window, WindowConfig};
pub use metrics::{LegCounts, LegResult, Metrics, Report};
pub use recovery::{ForkPoint, Manifest, Snapshot};

// Scenario clock fields are u32 seconds. Bound external inputs to the same
// range so every computed pad endpoint has a lossless serde representation.
const LAST_INPUT: SimInstant = seconds(u32::MAX as u64);

/// Immutable data shared between forks. Dynamic reservations belong to State.
struct Network {
    spec: Scenario,
    routes: Vec<Vec<DVec3>>,
    epoch: SimEpoch,
    digest: ContentHash,
}

#[derive(Clone, Serialize)]
struct Traffic {
    phase: Phase,
    #[serde(with = "sim_instant_serde")]
    ready_at: SimInstant,
    booking: Option<Booking>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Injection {
    #[serde(with = "sim_instant_serde")]
    injected_at: SimInstant,
    closure: PadClosure,
}

#[derive(Clone, Serialize)]
enum Input {
    Exogenous(Injection),
    Actions(Vec<DeferDeparture>),
}

#[derive(Clone, Serialize)]
struct State {
    seed: u64,
    #[serde(with = "sim_instant_serde")]
    now: SimInstant,
    traffic: BTreeMap<String, Traffic>,
    agenda: BTreeSet<dispatch::Scheduled>,
    notices: BTreeMap<String, PadClosure>,
    action_ids: BTreeSet<String>,
    dirty: bool,
    inputs: Vec<Input>,
    truth: TruthFrame,
    pending: VecDeque<Vec<Entry<Motion>>>,
    delivered: Vec<Entry<Motion>>,
    events: Vec<Event>,
    outcomes: Vec<Execution>,
    event_digest: ContentHash,
    sequence: u64,
    airborne: usize,
    peak: usize,
    landed: usize,
    occupied: usize,
    reason: Option<StopReason>,
}

impl State {
    fn new(spec: &Scenario, seed: u64) -> Self {
        let traffic = spec
            .flights
            .iter()
            .map(|flight| {
                (
                    flight.id.clone(),
                    Traffic {
                        phase: Phase::Ground,
                        ready_at: seconds(flight.scheduled_s.into()),
                        booking: None,
                    },
                )
            })
            .collect();
        Self {
            seed,
            now: SimInstant::START,
            traffic,
            agenda: BTreeSet::new(),
            notices: BTreeMap::new(),
            action_ids: BTreeSet::new(),
            dirty: true,
            inputs: Vec::new(),
            truth: TruthFrame {
                at: SimInstant::START,
                aircraft: Vec::new(),
            },
            pending: VecDeque::new(),
            delivered: Vec::new(),
            events: Vec::new(),
            outcomes: Vec::new(),
            event_digest: DomainHasher::new(b"sim-airspace:events:v1").finish(),
            sequence: 0,
            airborne: 0,
            peak: 0,
            landed: 0,
            occupied: 0,
            reason: None,
        }
    }

    fn running(&self) -> Result<(), Error> {
        if self.reason.is_some() {
            Err(Error::Finished)
        } else {
            Ok(())
        }
    }
}

/// One independently advancing world, always exposed at a pre-dispatch boundary.
pub struct AirspaceEnv {
    network: Arc<Network>,
    state: State,
    parent: Option<ForkPoint>,
    #[cfg(feature = "episode-bridge")]
    bridge: Option<bridge::Bridge>,
}

impl AirspaceEnv {
    // Preparation sorts the immutable schedule by unique flight id. The
    // state map has exactly these keys and never adds or removes a flight.
    fn flights(&self) -> impl Iterator<Item = (&Flight, &Traffic)> {
        self.scenario()
            .flights
            .iter()
            .zip(self.state.traffic.values())
    }

    /// Validate, initialize at seed zero and publish the first observation.
    pub fn new(mut spec: Scenario) -> Result<Self, Error> {
        let epoch = spec.prepare()?;
        let mut hash = DomainHasher::new(b"sim-airspace:scenario:v1");
        hash.write_hash(epoch.content_hash());
        hash.write_bytes(&serde_json::to_vec(&spec)?);
        let routes = observation::routes(&spec)?;
        let network = Network {
            spec,
            routes,
            epoch,
            digest: hash.finish(),
        };
        Self::initialize(Arc::new(network), 0)
    }

    fn initialize(network: Arc<Network>, seed: u64) -> Result<Self, Error> {
        #[cfg(not(feature = "episode-bridge"))]
        if network.spec.cruise.is_some() {
            return Err(Error::BridgeDisabled);
        }
        let mut env = Self {
            #[cfg(feature = "episode-bridge")]
            bridge: bridge::Bridge::new(&network.spec, seed)?,
            state: State::new(&network.spec, seed),
            network,
            parent: None,
        };
        env.sample()?;
        Ok(env)
    }

    /// Start a fresh trial. No policy object or input from a previous run is retained.
    pub fn reset(&mut self, seed: u64) -> Result<ObservationFrame, Error> {
        *self = Self::initialize(self.network.clone(), seed)?;
        Ok(self.observe())
    }

    /// Validated, normalized researcher configuration.
    #[must_use]
    pub fn scenario(&self) -> &Scenario {
        &self.network.spec
    }

    /// Shared scenario clock mapping, including its time-scale catalog.
    #[must_use]
    pub fn epoch(&self) -> &SimEpoch {
        &self.network.epoch
    }

    /// Exact decision time.
    #[must_use]
    pub fn now(&self) -> SimInstant {
        self.state.now
    }

    /// Current end condition.
    #[must_use]
    pub fn reason(&self) -> Option<StopReason> {
        self.state.reason
    }

    /// Exact state for evaluation only.
    #[must_use]
    pub fn truth(&self) -> &TruthFrame {
        &self.state.truth
    }

    /// Digest of the ordered public dispatch and action execution ledgers.
    #[must_use]
    pub fn event_digest(&self) -> String {
        self.state.event_digest.to_hex()
    }

    /// Queue a research intervention. Immediate announcements change the current
    /// observation without advancing the clock or resampling any measurement.
    pub fn close_pad(&mut self, closure: PadClosure) -> Result<ObservationFrame, Error> {
        self.state.running()?;
        self.validate_notice(&closure)?;
        let now = self.now();
        self.state.inject(now, closure)?;
        Ok(self.observe())
    }

    /// Validate the entire command list, dispatch and advance one decision.
    pub fn step(&mut self, actions: &[DeferDeparture]) -> Result<Step, Error> {
        self.advance_to(self.now().advanced(self.scenario().period()), actions)
    }

    /// Apply commands at the current decision and fill intermediate decisions
    /// with baseline dispatch. An empty request at the current time is a read.
    pub fn advance_to(
        &mut self,
        target: SimInstant,
        actions: &[DeferDeparture],
    ) -> Result<Step, Error> {
        if target < self.now() {
            return Err(Error::PastTimestamp);
        }
        if target == self.now() {
            if !actions.is_empty() {
                return Err(Error::Boundary);
            }
            return Ok(self.result(Vec::new(), Vec::new()));
        }
        self.state.running()?;
        let period = self.scenario().period();
        if !target.ticks_u128().is_multiple_of(period.ticks_u128()) {
            return Err(Error::Boundary);
        }
        self.state.validate(actions)?;
        self.state.accept(actions)?;
        while self.now() < target && self.reason().is_none() {
            let end = self.now().advanced(period);
            #[cfg(feature = "episode-bridge")]
            let end = if let Some(live) = &mut self.bridge
                && let Some(stop) = live.advance(end)?
            {
                self.state.reason = Some(StopReason::EpisodeTerminated);
                stop
            } else {
                end
            };
            self.state.advance(&self.network.spec, end)?;
            self.finish_boundary(end)?;
        }
        let events = std::mem::take(&mut self.state.events);
        let outcomes = std::mem::take(&mut self.state.outcomes);
        Ok(self.result(events, outcomes))
    }

    fn finish_boundary(&mut self, end: SimInstant) -> Result<(), Error> {
        self.state.now = end;
        if self.scenario().cruise.is_none()
            && self.state.landed == self.state.traffic.len()
            && self.state.occupied == 0
        {
            self.state.reason = Some(StopReason::Complete);
        }
        if self.reason().is_none() && end >= seconds(self.scenario().horizon_s.into()) {
            self.state.reason = Some(StopReason::Horizon);
        }
        self.sample()
    }

    fn result(&self, events: Vec<Event>, outcomes: Vec<Execution>) -> Step {
        let truncated = self.reason() == Some(StopReason::Horizon);
        Step {
            at: self.now(),
            observation: self.observe(),
            events,
            outcomes,
            terminated: self.reason().is_some() && !truncated,
            truncated,
            reason: self.reason(),
        }
    }

    fn inputs(&self) -> &[Input] {
        &self.state.inputs
    }
}
