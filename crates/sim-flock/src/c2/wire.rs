//! Wire-compatible command and telemetry snapshot frames exchanged between `sim-flock`,
//! `simulate-app`'s local bridge, and `Sokoly-App`.

use serde::{Deserialize, Serialize};

use crate::c2::types::{
    BatteryRotationPolicy, C2Event, CohortConfig, CohortRole, ExternalActor, ExternalActorView,
    Faction, Perspective, PhaseRegime, SpatialField, TransferFraction, TurnWaveImpulse,
};
use crate::metrics::FlockMetrics;

/// Wire-compatible command accepted by `sim-flock` and the `simulate-app` local bridge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum SwarmControlCommand {
    /// Transfer a percentage of agents from one cohort to another.
    TransferFraction(TransferFraction),
    /// Install or update the automatic battery rotation policy.
    SetBatteryRotation(BatteryRotationPolicy),
    /// Insert or update a cohort configuration.
    UpsertCohort(CohortConfig),
    /// Insert or update a spatial control field.
    UpsertField(SpatialField),
    /// Remove a spatial control field by id.
    RemoveField {
        /// Field identifier to remove.
        id: u32,
    },
    /// Insert or update a hero external actor.
    UpsertActor(ExternalActor),
    /// Remove a hero external actor by id.
    RemoveActor {
        /// Actor identifier to remove.
        id: u32,
    },
    /// Inject a transient turn-wave impulse.
    TriggerTurnWave(TurnWaveImpulse),
    /// Manually rotate the lowest-battery fraction of a cohort to RTB (+ backfill if enabled).
    TriggerManualRotation {
        /// Active cohort to rotate from.
        from_cohort: u8,
        /// Fraction of cohort to rotate (`0.0..=1.0`).
        fraction: f32,
    },
    /// Steer collective coupling parameters toward a target `$P$`–`$M$` regime.
    SetPhaseRegime {
        /// Target collective regime.
        regime: PhaseRegime,
    },
    /// Load a built-in coupled drill scenario.
    LoadDrill {
        /// Drill identifier (`"counter_swarm_drill"` or `"murmuration_filming"`).
        drill: String,
        /// Total agent count.
        agent_count: usize,
        /// Deterministic seed.
        seed: u64,
    },
    /// Request an on-demand 3D key clip render (handled by `simulate-app` bridge).
    RequestKeyClip {
        /// Identifier / filename stem for the clip.
        clip_id: String,
        /// Requested clip duration in seconds.
        duration_s: u32,
    },
}

/// Exact internal telemetry for a cohort visible to the requesting perspective.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CohortTelemetry {
    /// Cohort identifier.
    pub cohort_id: u8,
    /// Cohort callsign / label.
    pub label: String,
    /// Owning faction.
    pub faction: Faction,
    /// Tactical role.
    pub role: CohortRole,
    /// Number of agents currently assigned to this cohort.
    pub count: usize,
    /// Active-role agent count (equals `count` for active roles, `0` for RTB/Reserve).
    pub active_count: usize,
    /// RTB-role agent count.
    pub rtb_count: usize,
    /// Reserve-role agent count.
    pub reserve_count: usize,
    /// Exact centroid in local metres.
    pub centroid: [f32; 3],
    /// 1-sigma spatial standard deviation `[sx, sy, sz]` in metres (continuum lobe radii).
    pub radius_sigma: [f32; 3],
    /// Mean velocity vector (m/s).
    pub mean_vel: [f32; 3],
    /// Cohort polarization `$P \in [0, 1]$`.
    pub polarization: f32,
    /// Cohort milling rotation `$M \in [0, 1]$`.
    pub milling: f32,
    /// Mean remaining battery percentage `[0, 100]`.
    pub mean_battery_pct: f32,
    /// Minimum remaining battery percentage `[0, 100]`.
    pub min_battery_pct: f32,
    /// Cumulative number of agents rotated out of this cohort to RTB.
    pub rotations_rtb: u64,
    /// Cumulative number of reserve agents backfilled into this cohort.
    pub rotations_backfill: u64,
}

/// Partial-information enemy collective contact sensed within friendly sensor envelopes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensedContactLobe {
    /// Deterministic track identifier (does not expose internal enemy cohort taxonomy).
    pub track_id: u32,
    /// Detected faction.
    pub faction: Faction,
    /// Estimated centroid in local metres (includes deterministic range-scaled noise).
    pub centroid: [f32; 3],
    /// 1-sigma uncertainty radius in metres (grows with range and staleness).
    pub uncertainty_radius_m: f32,
    /// Approximate detected agent count inside sensor coverage.
    pub estimated_count: usize,
    /// Estimated mean velocity hint (m/s).
    pub last_vel_hint: [f32; 3],
    /// Time elapsed since last fresh sensor fix (s).
    pub staleness_s: f32,
    /// Track confidence in `[0.0, 1.0]`.
    pub confidence: f32,
}

/// Honest perspective-filtered telemetry snapshot emitted by [`crate::FlockWorld::observe`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactionObservationSnapshot {
    /// Deterministic step index.
    pub step_index: u64,
    /// Simulation time in seconds.
    pub time_s: f32,
    /// Perspective from which this snapshot was generated.
    pub perspective: Perspective,
    /// Deterministic world kinematic state hash.
    pub state_hash_u64: u64,
    /// Macro collective-motion metrics (scoped to visible entities).
    pub macro_metrics: FlockMetrics,
    /// Exact telemetry for friendly cohorts (or all cohorts under `GroundTruth`).
    #[serde(default)]
    pub cohorts: Vec<CohortTelemetry>,
    /// Honest partial-info enemy contact lobes (empty under `GroundTruth`).
    #[serde(default)]
    pub sensed_contacts: Vec<SensedContactLobe>,
    /// Visible external actors (own actors exact; enemy actors only if sensed).
    #[serde(default)]
    pub actors: Vec<ExternalActorView>,
    /// Visible spatial fields (own faction + neutral only; never leaks enemy intent).
    #[serde(default)]
    pub fields: Vec<SpatialField>,
    /// Recent C2 events visible to this perspective.
    #[serde(default)]
    pub recent_events: Vec<C2Event>,
    /// Active battery rotation policy visible to this perspective (own faction only).
    #[serde(default)]
    pub rotation_policy: Option<BatteryRotationPolicy>,
    /// Active transient turn-wave impulses visible to this perspective.
    #[serde(default)]
    pub turn_waves: Vec<TurnWaveImpulse>,
}
