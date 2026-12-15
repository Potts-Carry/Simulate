use serde::{Deserialize, Serialize};
use sim_spacetime::{SimInstant, sim_instant_serde};

use crate::{Booking, Flight, PadClosure, Vertiport};

/// Spatial and resource conventions included with every observation and run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    /// Dynamics of scheduled legs.
    pub traffic_fidelity: String,
    /// Optional additional dynamics, public only after first delivery.
    pub background: Option<String>,
    /// Reference axes for reported vectors.
    pub coordinates: String,
    /// Linear position and route height unit.
    pub position_unit: String,
    /// Velocity component unit.
    pub velocity_unit: String,
    /// Angular unit for route latitude and longitude.
    pub route_angle_unit: String,
    /// Reference surface for waypoint heights.
    pub altitude_datum: String,
    /// Capacity assumption for parking beyond the pads.
    pub stand_capacity: String,
}

impl Model {
    pub(crate) fn description(cruise: bool) -> Self {
        Self {
            traffic_fidelity: "event_driven_linear_segments".into(),
            background: cruise.then(|| "CorridorNominalCruise/Kinematic".into()),
            coordinates: "WGS84 ECEF".into(),
            position_unit: "m".into(),
            velocity_unit: "m/s".into(),
            route_angle_unit: "degree".into(),
            altitude_datum: "WGS84 ellipsoid".into(),
            stand_capacity: "unlimited".into(),
        }
    }
}

/// First-party source of a policy-visible entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Resource catalog known at reset.
    Catalog,
    /// Dispatch desk's current schedule and reservations.
    Dispatch,
    /// Published pad notice.
    Notice,
    /// Delayed simulated traffic sensor.
    Sensor,
    /// No report has yet arrived for this publicly registered aircraft.
    AwaitingReport,
}

/// Mask for measurement fields. True means absent. Metadata has neither field missing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Missing {
    /// No usable position vector.
    pub position: bool,
    /// No usable velocity vector.
    pub velocity: bool,
}

/// One delivered record. No future announcement counters or evaluator metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry<T> {
    /// Stable id of a port, flight, notice or aircraft.
    pub entity_id: String,
    /// Measurement or publication time.
    #[serde(with = "sim_instant_serde")]
    pub observed_at: SimInstant,
    /// Earliest availability to a decision maker.
    #[serde(with = "sim_instant_serde")]
    pub available_at: SimInstant,
    /// Producer of this record.
    pub source: Source,
    /// Whether the payload is usable.
    pub valid: bool,
    /// Per-field missingness.
    pub missing: Missing,
    /// Typed record.
    pub value: T,
}

impl<T> Entry<T> {
    pub(crate) fn immediate(id: &str, at: SimInstant, source: Source, value: T) -> Self {
        Self {
            entity_id: id.into(),
            observed_at: at,
            available_at: at,
            source,
            valid: true,
            missing: Missing::default(),
            value,
        }
    }
}

/// Operational phase reported by the dispatch desk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Waiting at the origin stand.
    Ground,
    /// Departed and committed to the destination.
    Airborne,
    /// Landed, possibly still occupying the pad.
    Arrived,
}

/// A sparse flight-to-resource relation, with planned times distinct from actual events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightView {
    /// Schedule announced at initialization, including both vertiport ids.
    pub schedule: Flight,
    /// Observed dispatch status.
    pub phase: Phase,
    /// Scheduled time including any accepted holds.
    #[serde(with = "sim_instant_serde")]
    pub ready_at: SimInstant,
    /// Proposed slots while grounded, committed slots after departure.
    pub reservation: Option<Booking>,
}

/// A public position and velocity report. Missing reports carry no numeric substitute.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    /// WGS84 Earth-fixed X/Y/Z position in metres.
    pub position_ecef_m: Option<[f64; 3]>,
    /// Earth-fixed velocity components in metres per second.
    pub velocity_ecef_mps: Option<[f64; 3]>,
}

/// One known command opportunity for the flight named by its entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    /// A hold must extend beyond this instant.
    #[serde(with = "sim_instant_serde")]
    pub defer_after: SimInstant,
}

/// Entire policy input. All record availability times are at or before `at`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationFrame {
    /// Public decision boundary.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// Fidelity, frame and units.
    pub model: Model,
    /// Published resource nodes.
    pub ports: Vec<Entry<Vertiport>>,
    /// Public edges to port and booked pad nodes.
    pub flights: Vec<Entry<FlightView>>,
    /// Announced intervals only, including expired notices.
    pub notices: Vec<Entry<PadClosure>>,
    /// Most recent delivered measurement per known aircraft.
    pub motion: Vec<Entry<Motion>>,
    /// Permitted deferrals. An empty command list always selects baseline dispatch.
    pub candidates: Vec<Entry<Candidate>>,
}

/// Exact evaluator-only state of a registered aircraft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AircraftTruth {
    /// Stable airframe id.
    pub aircraft_id: String,
    /// Dispatch state, or airborne for the cruise.
    pub phase: Phase,
    /// Exact ECEF position in metres.
    pub position_ecef_m: [f64; 3],
    /// Exact ECEF velocity in metres per second.
    pub velocity_ecef_mps: [f64; 3],
    /// Native dynamics state, only for the live episode.
    pub episode: Option<EpisodeTruth>,
}

/// Additional evaluator telemetry from the fixed-wing episode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EpisodeTruth {
    /// Number of completed native steps.
    pub step: u64,
    /// Body to ECEF quaternion in XYZW order.
    pub attitude_xyzw: [f64; 4],
    /// Body angular velocity in radians per second.
    pub angular_rate_body_rad_s: [f64; 3],
    /// Last applied roll, pitch, yaw and throttle.
    pub controls: [f64; 4],
}

/// State at a decision time, never supplied to the policy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TruthFrame {
    /// Simulation time of the states.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// Unmasked, undelayed samples.
    pub aircraft: Vec<AircraftTruth>,
}
