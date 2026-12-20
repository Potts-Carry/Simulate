//! Domain types for engagement requests, Pk models, intercept outcomes, and BDA reports.

use serde::{Deserialize, Serialize};
use sim_geo::Geodetic;
use sim_oms::ElementId;
use sim_spacetime::{
    ContentHash, DataProvenance, SimInstant, exp, geodetic_serde, sim_instant_serde,
};

use crate::damage::{ServiceDamageTransition, SubsystemDamageTransition};

/// Guidance law governing deterministic intercept miss-distance calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GuidanceMode {
    /// Proportional navigation homing guidance (highest terminal accuracy).
    ProportionalNavigation,
    /// Command line-of-sight guidance (moderate jamming sensitivity).
    CommandLineOfSight,
    /// Unguided ballistic trajectory (range-sensitive dispersion).
    Ballistic,
}

/// Parametric probability-of-kill (`Pk`) model with range, closing-speed, and jamming terms.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PkModel {
    /// Nominal single-shot Pk at optimal range with zero jamming (`[0.0, 1.0]`).
    pub base_pk: f64,
    /// Maximum effective kinematic range in metres.
    pub max_effective_range_m: f64,
    /// Lethal warhead blast/frag radius in metres.
    pub lethal_radius_m: f64,
    /// Fractional degradation multiplier applied to jamming intensity (`[0.0, 1.0]`).
    pub jamming_sensitivity: f64,
    /// Lower clamp on evaluated Pk.
    pub min_pk: f64,
    /// Upper clamp on evaluated Pk.
    pub max_pk: f64,
}

impl Default for PkModel {
    fn default() -> Self {
        Self {
            base_pk: 0.72,
            max_effective_range_m: 60_000.0,
            lethal_radius_m: 25.0,
            jamming_sensitivity: 0.55,
            min_pk: 0.02,
            max_pk: 0.96,
        }
    }
}

impl PkModel {
    /// Evaluates deterministic single-shot `Pk` in `[min_pk, max_pk]`.
    #[must_use]
    pub fn evaluate(
        &self,
        range_m: f64,
        closing_speed_mps: f64,
        jamming_degradation: f64,
        guidance: GuidanceMode,
    ) -> f64 {
        let range_ratio = (range_m.max(0.0) / self.max_effective_range_m.max(1.0)).clamp(0.0, 3.0);
        let range_factor = exp(-0.85 * range_ratio * range_ratio);
        let closing_bonus = if closing_speed_mps > 0.0 {
            (closing_speed_mps / 1_200.0).clamp(0.0, 0.15)
        } else {
            -0.12
        };
        let guidance_factor = match guidance {
            GuidanceMode::ProportionalNavigation => 1.0,
            GuidanceMode::CommandLineOfSight => 0.86,
            GuidanceMode::Ballistic => 0.62,
        };
        let jam_factor = (1.0
            - jamming_degradation.clamp(0.0, 1.0) * self.jamming_sensitivity.clamp(0.0, 1.0))
        .clamp(0.1, 1.0);
        ((self.base_pk + closing_bonus) * range_factor * guidance_factor * jam_factor)
            .clamp(self.min_pk, self.max_pk)
    }
}

/// Request to evaluate one deterministic engagement against a registered target platform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngagementRequest {
    /// Unique engagement identifier.
    pub engagement_id: String,
    /// Attacking platform or weapon element identifier.
    pub shooter_id: ElementId,
    /// Defending target platform identifier.
    pub target_id: ElementId,
    /// Shooter geodetic position at launch/evaluation.
    #[serde(with = "geodetic_serde")]
    pub shooter_pos: Geodetic,
    /// Shooter velocity vector in local NED m/s.
    pub shooter_vel_ned_mps: [f64; 3],
    /// Target geodetic position at evaluation.
    #[serde(with = "geodetic_serde")]
    pub target_pos: Geodetic,
    /// Target velocity vector in local NED m/s.
    pub target_vel_ned_mps: [f64; 3],
    /// Munition average flyout speed in m/s.
    pub munition_speed_mps: f64,
    /// Guidance mode.
    pub guidance: GuidanceMode,
    /// Optional per-shot Pk model (defaults to [`PkModel::default`]).
    pub pk_model: PkModel,
    /// Normalized jamming/CM degradation affecting guidance (`[0.0, 1.0]`).
    pub jamming_degradation: f64,
    /// Evaluation timestamp on master simulation clock.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// Logical counterfactual branch or run label for provenance metadata.
    pub branch_id: String,
    /// Evidence classification tag (`Simulated` or `Predicted` in wargaming forks).
    pub evidence_tag: EvidenceTag,
}

/// Deterministic intercept outcome classification.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum InterceptOutcome {
    /// Munition missed outside lethal radius.
    Miss {
        /// Closest approach miss distance in metres.
        miss_distance_m: f64,
    },
    /// Proximity fuze detonation inside lethal radius.
    ProximityHit {
        /// Closest approach miss distance in metres.
        miss_distance_m: f64,
        /// Normalized physical hit severity in `(0.0, 1.0]`.
        severity: f64,
    },
    /// Direct kinetic impact.
    DirectHit {
        /// Closest approach miss distance in metres.
        miss_distance_m: f64,
        /// Normalized physical hit severity in `(0.0, 1.0]`.
        severity: f64,
    },
}

impl InterceptOutcome {
    /// Returns the normalized physical hit severity (`0.0` for a miss).
    #[must_use]
    pub const fn severity(self) -> f64 {
        match self {
            Self::Miss { .. } => 0.0,
            Self::ProximityHit { severity, .. } | Self::DirectHit { severity, .. } => severity,
        }
    }

    /// Returns `true` when the engagement achieved a hit.
    #[must_use]
    pub const fn is_hit(self) -> bool {
        !matches!(self, Self::Miss { .. })
    }
}

/// Provenance evidence classification aligned with `EvidenceLayer::Facts` vs `Predictions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EvidenceTag {
    /// Synthetic deterministic simulation output.
    Simulated,
    /// Counterfactual or forecasted branch prediction.
    Predicted,
    /// Directly observed sensor measurement.
    Measured,
    /// Operator or third-party report.
    Reported,
    /// Post-hoc reconstructed assessment.
    Reconstructed,
}

/// Structured Battle Damage Assessment (`BDA`) record produced for each engagement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BdaReport {
    /// Unique BDA report identifier.
    pub report_id: String,
    /// Referenced engagement identifier.
    pub engagement_id: String,
    /// Attacking element identifier.
    pub shooter_id: ElementId,
    /// Evaluated target platform identifier.
    pub target_id: ElementId,
    /// Master-clock timestamp of assessment.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// Slant range at engagement evaluation in metres.
    pub range_m: f64,
    /// Estimated time-of-flight to intercept in seconds.
    pub time_to_intercept_s: f64,
    /// Deterministic Pk value evaluated prior to RNG draw.
    pub pk_evaluated: f64,
    /// Uniform RNG draw in `[0.0, 1.0)` used to resolve the engagement.
    pub rng_draw: f64,
    /// Physical intercept outcome classification.
    pub outcome: InterceptOutcome,
    /// OMS subsystem state transitions caused by this engagement.
    pub subsystem_transitions: Vec<SubsystemDamageTransition>,
    /// OMS service state transitions caused by this engagement.
    pub service_transitions: Vec<ServiceDamageTransition>,
    /// `true` when every registered subsystem reached `Shutdown` or service reached `Inoperable`.
    pub platform_killed: bool,
    /// Counterfactual branch identifier.
    pub branch_id: String,
    /// Evidence classification tag (`Simulated`/`Predicted` for wargaming runs).
    pub evidence_tag: EvidenceTag,
    /// Canonical `sim-spacetime` dataset provenance metadata.
    pub provenance: DataProvenance,
    /// Canonical SHA-256 content digest of this BDA report.
    pub report_digest: ContentHash,
}
