//! Policy commands, public events and driver-only inputs.

use serde::{Deserialize, Serialize};
use sim_spacetime::{SimInstant, sim_instant_serde};

mod frames;
pub use frames::{
    AircraftTruth, Candidate, Entry, EpisodeTruth, FlightView, Missing, Model, Motion,
    ObservationFrame, Phase, Source, TruthFrame,
};

/// Format of the scenario, transcript and window records.
pub const AIRSPACE_SCHEMA_VERSION: u32 = 1;

/// Rejections occur before applying any member of an invalid input batch.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Unrecognized scenario or transcript format.
    #[error("unsupported airspace schema {0}")]
    Schema(u32),
    /// Malformed scenario or query.
    #[error("invalid airspace input: {0}")]
    Invalid(&'static str),
    /// A geometry or model parameter is NaN or infinite.
    #[error("non-finite {0}")]
    NonFinite(&'static str),
    /// Entity, operation or intervention identifier was reused.
    #[error("duplicate id: {0}")]
    DuplicateId(String),
    /// An action or route named a missing flight, port or pad.
    #[error("unknown resource: {0}")]
    UnknownResource(String),
    /// Another action targets this flight or its current state precludes the action.
    #[error("conflicting action for flight {0}")]
    Conflict(String),
    /// Command refers to an instant already processed.
    #[error("timestamp precedes the current decision")]
    PastTimestamp,
    /// Action or requested decision is off the decision grid.
    #[error("expected the current command timestamp or an aligned target")]
    Boundary,
    /// No decisions remain.
    #[error("world has already finished")]
    Finished,
    /// Rejected without changing the receiving world.
    #[error("snapshot belongs to an incompatible scenario")]
    IncompatibleSnapshot,
    /// Exogenous input or transcript has been lost or changed.
    #[error("airspace replay mismatch")]
    Replay,
    /// Configuration requires the optional native episode bridge.
    #[error("enable feature episode-bridge for fixed-wing traffic")]
    BridgeDisabled,
    /// Failure of the CPU episode.
    #[cfg(feature = "episode-bridge")]
    #[error("fixed-wing episode: {0}")]
    Episode(#[from] sim_scenario::ScenarioError),
    /// Simulation clock conversion failed.
    #[error(transparent)]
    Time(#[from] sim_spacetime::TimeError),
    /// Failed decoding a scenario or transcript.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// File or stream transport failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// An external policy could not produce decisions.
    #[error("policy: {0}")]
    Policy(String),
}

/// The v1 policy command. Sets an absolute lower bound on takeoff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeferDeparture {
    /// Stable id unique in this world.
    pub id: String,
    /// Decision boundary at which the command is submitted.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// Flight still on its origin stand.
    pub flight_id: String,
    /// Earliest permitted departure after this hold.
    #[serde(with = "sim_instant_serde")]
    pub until: SimInstant,
}

impl DeferDeparture {
    /// Hold a flight on the ground until an absolute scenario time.
    #[must_use]
    pub fn new(id: &str, at: SimInstant, flight_id: &str, until: SimInstant) -> Self {
        Self {
            id: id.into(),
            at,
            flight_id: flight_id.into(),
            until,
        }
    }
}

/// Driver-only input until the announcement time, then a public notice.
/// The effective interval is half-open. Airborne commitments stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadClosure {
    /// Stable notice id.
    pub id: String,
    /// A single pad, independent of adjacent pads at the same port.
    pub pad_id: String,
    /// When dispatch and policies first learn of the closure.
    #[serde(with = "sim_instant_serde")]
    pub announced_at: SimInstant,
    /// First unavailable instant.
    #[serde(with = "sim_instant_serde")]
    pub start: SimInstant,
    /// First available instant after this closure.
    #[serde(with = "sim_instant_serde")]
    pub end: SimInstant,
}

/// Exclusive half-open pad operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    /// Pad at this end of the route.
    pub pad_id: String,
    /// First occupied instant, also the takeoff or touchdown time.
    #[serde(with = "sim_instant_serde")]
    pub start: SimInstant,
    /// First free instant.
    #[serde(with = "sim_instant_serde")]
    pub end: SimInstant,
}

/// Both ends are reserved as a single transaction before takeoff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Booking {
    /// Origin pad.
    pub departure: Slot,
    /// Destination pad.
    pub arrival: Slot,
}

/// A command may take effect now and finish in a later step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// Presented at a decision.
    Submitted,
    /// Entire action set validated.
    Accepted,
    /// Hold is enforced.
    Effective,
    /// Requested hold elapsed. Pad availability can still delay takeoff.
    Completed,
}

/// Execution ledger, distinct from policy inputs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Execution {
    /// Stable monotonically increasing public sequence number.
    pub sequence: u64,
    /// Command being executed.
    pub action_id: String,
    /// Instant of this stage.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// Transition of the command.
    pub stage: Stage,
}

/// Public dispatch log. Future inputs never allocate public sequence numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    /// Sequence shared with the execution ledger.
    pub sequence: u64,
    /// Event time, possibly between decisions.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// Flight id for a resource operation, notice id for a closure.
    pub entity_id: String,
    /// What changed.
    pub kind: EventKind,
}

/// Dispatch changes in deterministic order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// Both operations were booked.
    Reserved(Booking),
    /// A ground plan was withdrawn before replanning.
    Cancelled(Booking),
    /// Origin operation started.
    Departed(Slot),
    /// Destination operation started.
    Arrived(Slot),
    /// End of either operation.
    Released(Slot),
    /// Effective interval became known.
    Announced(PadClosure),
    /// Start of the named notice's interval.
    ClosureStarted(String),
    /// End of the named notice's interval.
    ClosureEnded(String),
}

/// Why the last boundary has no subsequent decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// All flights landed and released their pads.
    Complete,
    /// Configured duration reached with work still pending.
    Horizon,
    /// The live episode reached the ground.
    EpisodeTerminated,
}

/// One or more consecutive decisions. Intermediate records keep their original times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// Reached decision time.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// Public view before the next dispatch.
    pub observation: ObservationFrame,
    /// Dispatch events since the preceding call.
    pub events: Vec<Event>,
    /// Action lifecycle transitions, including holds that elapsed in this interval.
    pub outcomes: Vec<Execution>,
    /// A natural ending was reached.
    pub terminated: bool,
    /// Duration budget exhausted before a natural ending.
    pub truncated: bool,
    /// Present precisely at a final boundary.
    pub reason: Option<StopReason>,
}
