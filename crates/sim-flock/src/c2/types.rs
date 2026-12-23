//! Core data types for collective swarm C2: cohorts, `TransferFraction`, `BatteryRotationPolicy`,
//! `SpatialField`, `ExternalActor`, `TurnWaveImpulse`, and discrete `C2Event`s.

use serde::{Deserialize, Serialize};

/// Maximum number of distinct cohorts supported in a single world.
pub const MAX_COHORTS: usize = 16;

/// Team or allegiance owning a cohort, spatial field, or external actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Faction {
    /// Friendly blue collective.
    Blue,
    /// Opposing red collective.
    Red,
    /// Unaligned environmental or neutral entities.
    Neutral,
}

/// Fog-of-war observation viewpoint for [`crate::FactionObservationSnapshot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Perspective {
    /// Omniscient ground truth (evaluation / umpire view).
    GroundTruth,
    /// Honest Blue partial-information view (own telemetry + sensed Red contacts only).
    Blue,
    /// Honest Red partial-information view (own telemetry + sensed Blue contacts only).
    Red,
}

/// Tactical mission role assigned to a cohort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CohortRole {
    /// Primary effort collective.
    Main,
    /// Detached flanking or split lobe.
    Flank,
    /// Escort or protective screen.
    Escort,
    /// Forward reconnaissance / sensor screen.
    Recon,
    /// Healthy reserve orbiting home base ready to backfill.
    Reserve,
    /// Low-battery cohort returning to home base to recharge.
    Rtb,
    /// Cinematography / murmuration subject collective.
    FilmingTarget,
}

/// Emergent collective motion regime selectable on the `$P$`–`$M$` phase-space plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseRegime {
    /// Cohesive sweeping murmuration ribbon (moderate `$P$`, banking waves).
    Ribbon,
    /// Hollow-core milling torus (low `$P$`, high `$M$`).
    Torus,
    /// High-alignment parallel migration stream (high `$P$`, low `$M$`).
    Stream,
    /// Evasive split / counter-swarm dispersion (elevated separation & responsiveness).
    Split,
}

/// Built-in coupled C2 mission drills available in `sim-flock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrillKind {
    /// Red vs Blue counter-swarm corridor drill with Transfer X%, battery rotation, and Red Falcon.
    CounterSwarmDrill,
    /// Dusk murmuration cinematography drill with Shepherd herding, turn waves, and `CAM-1`.
    MurmurationFilming,
}

impl DrillKind {
    /// Parses a drill identifier from CLI or wire JSON strings.
    #[must_use]
    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "drill" | "counter_swarm" | "counter_swarm_drill" | "red_blue" => {
                Some(Self::CounterSwarmDrill)
            }
            "filming" | "cinematography" | "murmuration_filming" | "murmuration" => {
                Some(Self::MurmurationFilming)
            }
            _ => None,
        }
    }

    /// Stable wire identifier string.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::CounterSwarmDrill => "counter_swarm_drill",
            Self::MurmurationFilming => "murmuration_filming",
        }
    }
}

/// Configuration of a single cohort within a collective.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CohortConfig {
    /// Compact SoA cohort identifier (`0..16`).
    pub cohort_id: u8,
    /// Human-readable cohort callsign or label.
    pub label: String,
    /// Owning faction.
    pub faction: Faction,
    /// Current tactical role.
    pub role: CohortRole,
    /// Primary spatial goal in local frame `(x=east, y=up, z=south)` metres.
    pub goal: [f32; 3],
    /// Home base / roost anchor in local metres (used by RTB and Reserve cohorts).
    pub home_base: [f32; 3],
    /// Preferred cruise speed (m/s).
    pub target_speed_mps: f32,
    /// Battery consumption rate while airborne/active (`% / s`).
    pub drain_pct_per_s: f32,
    /// Battery recharge rate while inside home base radius (`% / s`).
    pub recharge_pct_per_s: f32,
    /// Honest sensor detection radius around this cohort's centroid (m).
    pub sensor_radius_m: f32,
}

/// Selection rule deciding which agents move during a [`TransferFraction`] command.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum TransferCriteria {
    /// Select agents with the highest remaining battery percentage first.
    HighestBattery,
    /// Select agents with the lowest remaining battery percentage first.
    LowestBattery,
    /// Prefer agents inside (or closest to) a spatial lasso sphere.
    SpatialLasso {
        /// Lasso sphere center in local metres.
        center: [f32; 3],
        /// Lasso sphere radius in metres.
        radius_m: f32,
    },
    /// Prefer agents furthest along a flank direction axis.
    Flank {
        /// Flank projection vector in local frame.
        axis: [f32; 3],
    },
}

/// Mission-based collective reassignment transferring a fraction of one cohort into another.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransferFraction {
    /// Source cohort id.
    pub from_cohort: u8,
    /// Destination cohort id.
    pub to_cohort: u8,
    /// Fraction of source cohort to transfer, clamped to `[0.0, 1.0]`.
    pub fraction: f32,
    /// Selection criterion determining which members transfer.
    pub criteria: TransferCriteria,
}

/// Automatic resource-driven rotation policy routing low-battery agents to RTB and backfilling
/// from a healthy reserve cohort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatteryRotationPolicy {
    /// Enables automatic battery threshold checks every step.
    pub enabled: bool,
    /// Active mission cohort IDs monitored for low battery.
    pub active_cohorts: Vec<u8>,
    /// Cohort ID receiving agents below `low_battery_threshold_pct`.
    pub rtb_cohort: u8,
    /// Reserve cohort ID supplying healthy backfill agents and receiving recharged RTB agents.
    pub reserve_cohort: u8,
    /// Battery percentage below which an active agent rotates to RTB (e.g., `30.0`).
    pub low_battery_threshold_pct: f32,
    /// Battery percentage at which a recharging RTB agent becomes Reserve-ready (e.g., `85.0`).
    pub ready_battery_pct: f32,
    /// Local position of the recharge base / roost (m).
    pub home_base: [f32; 3],
    /// Radius around `home_base` within which RTB agents recharge (m).
    pub base_radius_m: f32,
    /// Automatically promote highest-battery Reserve agents to backfill vacated active slots.
    pub auto_backfill: bool,
}

/// Physical behavior of a [`SpatialField`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpatialFieldKind {
    /// Pulls agents toward `center`.
    Attractor {
        /// Peak acceleration magnitude (m/s²).
        strength: f32,
    },
    /// Pushes agents away from `center` (e.g. NFZ / hazard).
    Repulsor {
        /// Peak repulsion acceleration magnitude (m/s²).
        strength: f32,
    },
    /// Guides agents along a directional flow corridor.
    FlowCorridor {
        /// Unit (or unnormalized) flow direction vector.
        direction: [f32; 3],
        /// Peak corridor guidance acceleration (m/s²).
        strength: f32,
    },
    /// Induces tangential milling swirl around an axis.
    Vortex {
        /// Swirl axis vector.
        axis: [f32; 3],
        /// Tangential swirl acceleration (m/s²).
        swirl: f32,
    },
}

/// Localized spatial control field sculpted by an operator or scenario.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpatialField {
    /// Unique field identifier.
    pub id: u32,
    /// Optional faction restriction (`None` affects all factions, e.g. environmental hazard).
    pub faction_filter: Option<Faction>,
    /// Optional cohort restriction (`None` affects all cohorts in matching faction).
    pub cohort_filter: Option<u8>,
    /// Center position in local metres.
    pub center: [f32; 3],
    /// Influence radius in metres.
    pub radius_m: f32,
    /// Physical field behavior.
    pub kind: SpatialFieldKind,
}

/// Functional role of a hero [`ExternalActor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorRole {
    /// High-speed predator carving an evasive vacuole through opposing collectives.
    Predator,
    /// Friendly herding drone gently steering nearby cohorts along its flank/heading.
    Shepherd,
    /// Cinematography / recon camera drone tracking the collective without disrupting it.
    Camera,
}

/// Individually trackable hero actor interacting with collectives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalActor {
    /// Unique actor identifier.
    pub id: u32,
    /// Radio callsign (e.g., `"CAM-1"`, `"SHEPHERD-1"`, `"RED-FALCON-1"`).
    pub callsign: String,
    /// Owning faction.
    pub faction: Faction,
    /// Tactical role.
    pub role: ActorRole,
    /// Current local position (m).
    pub pos: [f32; 3],
    /// Current local velocity (m/s).
    pub vel: [f32; 3],
    /// Optional operator-commanded waypoint target (m).
    pub target: Option<[f32; 3]>,
    /// Sensor detection radius (m) contributing to the owning faction's partial-info picture.
    pub sensor_radius_m: f32,
    /// Radius over which this actor physically influences swarm agents (m).
    pub influence_radius_m: f32,
    /// Magnitude of physical repulsion/herding influence (m/s²).
    pub influence_strength: f32,
    /// Whether this actor is currently active.
    pub active: bool,
}

/// Perspective-filtered view of an [`ExternalActor`] inside [`crate::FactionObservationSnapshot`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalActorView {
    /// Unique actor identifier.
    pub id: u32,
    /// Callsign (or anonymized contact tag for enemy actors).
    pub callsign: String,
    /// Owning faction.
    pub faction: Faction,
    /// Functional role.
    pub role: ActorRole,
    /// Observed position in local metres.
    pub pos: [f32; 3],
    /// Observed velocity in m/s.
    pub vel: [f32; 3],
    /// Own-faction sensor radius (`0.0` for enemy contacts).
    pub sensor_radius_m: f32,
    /// Position uncertainty radius (`0.0` for own-faction / ground truth).
    pub uncertainty_radius_m: f32,
    /// Whether this actor is currently active.
    pub active: bool,
}

/// Localized inertial-spin turn-wave impulse injected into a cohort or flank.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TurnWaveImpulse {
    /// Impulse epicenter in local metres.
    pub origin: [f32; 3],
    /// Spatial radius over which torque is applied (m).
    pub radius_m: f32,
    /// Angular spin torque vector injected into ISM dynamics.
    pub torque: [f32; 3],
    /// Optional cohort filter.
    pub cohort_filter: Option<u8>,
    /// Remaining duration in seconds.
    pub ttl_s: f32,
}

/// Discrete C2 event emitted into telemetry snapshots and replay manifests.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum C2Event {
    /// A [`TransferFraction`] reassignment moved agents between cohorts.
    TransferExecuted {
        /// Simulation time (s).
        time_s: f32,
        /// Source cohort id.
        from_cohort: u8,
        /// Destination cohort id.
        to_cohort: u8,
        /// Exact number of agents reassigned.
        moved_count: usize,
    },
    /// Low-battery agents automatically rotated from an active cohort to RTB.
    RotationRtb {
        /// Simulation time (s).
        time_s: f32,
        /// Vacated active cohort id.
        from_cohort: u8,
        /// RTB cohort id.
        rtb_cohort: u8,
        /// Number of agents sent to RTB.
        count: usize,
    },
    /// Healthy Reserve agents automatically promoted into an active cohort.
    RotationBackfill {
        /// Simulation time (s).
        time_s: f32,
        /// Reserve cohort id.
        reserve_cohort: u8,
        /// Destination active cohort id.
        to_cohort: u8,
        /// Number of agents promoted.
        count: usize,
    },
    /// Recharged RTB agents completed charging and joined Reserve.
    RechargedToReserve {
        /// Simulation time (s).
        time_s: f32,
        /// Number of agents moved from RTB to Reserve.
        count: usize,
    },
    /// An operator or scenario injected a [`TurnWaveImpulse`].
    TurnWaveTriggered {
        /// Simulation time (s).
        time_s: f32,
        /// Impulse origin in local metres.
        origin: [f32; 3],
        /// Cohort the impulse was limited to; only that cohort's faction sees the event.
        #[serde(default)]
        cohort_filter: Option<u8>,
    },
    /// Phase regime weights were updated from the `$P$`–`$M$` plot.
    PhaseRegimeChanged {
        /// Simulation time (s).
        time_s: f32,
        /// Newly selected target regime.
        regime: PhaseRegime,
    },
}
