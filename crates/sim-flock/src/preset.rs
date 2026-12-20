//! Preset configurations and bio-inspired parameters for all seven flock models.

mod defaults;

use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Default agent count for visual showcase and interactive demo.
pub const DEFAULT_AGENT_COUNT: usize = 10_000;

/// Physical medium of a flocking preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DomainKind {
    /// Airborne bird flock (starlings / falcon).
    Avian,
    /// Underwater pelagic fish school (sardines / predator).
    Aquatic,
}

/// Neighbor selection rule governing agent interactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InteractionMode {
    /// Exact topological `k`-nearest-neighbor interaction (Ballerini et al., 2008).
    Topological {
        /// Number of nearest neighbors (typically 7 for starlings).
        k: usize,
    },
    /// Couzin et al. (2002) metric three-zone model (ZOR / ZOO / ZOA) with blind cone.
    MetricCouzin,
    /// Classic Reynolds (1987) metric separation/alignment/cohesion baseline.
    MetricBoids,
}

/// Predator kinematic behavior mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PredatorMode {
    /// No active predator.
    None,
    /// Fast oblique diving peregrine falcon slicing through a starling murmuration.
    FalconDive,
    /// Fast head-on/oblique slashing pelagic predator splitting a fish school.
    PelagicSlash,
}

/// The seven supported collective-motion presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FlockPreset {
    /// Topological k=7 starling murmuration with aerodynamic lift/drag & roll-to-turn banking.
    StarlingMurmurationRibbon,
    /// High-inertia Cavagna Inertial Spin Model with localized flank turn-wave crest.
    StarlingTurnWaveIsm,
    /// Starling murmuration pierced by an oblique diving peregrine falcon.
    FalconPredatorSplit,
    /// Couzin 3-zone hollow-core milling torus / sardine bait-ball.
    FishMillingTorus,
    /// Dynamic parallel school split into a teardrop vacuole & twin fountain arms.
    FishFountainVacuole,
    /// Burst-and-coast dipolar hydrodynamic parallel migration stream.
    FishParallelStream,
    /// Classic Reynolds (1987) fixed-radius metric Boids baseline control.
    ClassicBoidsBaseline,
}

impl FlockPreset {
    /// All seven presets in showcase order.
    pub const ALL: [FlockPreset; 7] = [
        Self::StarlingMurmurationRibbon,
        Self::StarlingTurnWaveIsm,
        Self::FalconPredatorSplit,
        Self::FishMillingTorus,
        Self::FishFountainVacuole,
        Self::FishParallelStream,
        Self::ClassicBoidsBaseline,
    ];

    /// Stable CLI / JSON identifier string.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::StarlingMurmurationRibbon => "starling_murmuration_ribbon",
            Self::StarlingTurnWaveIsm => "starling_turn_wave_ism",
            Self::FalconPredatorSplit => "falcon_predator_split",
            Self::FishMillingTorus => "fish_milling_torus",
            Self::FishFountainVacuole => "fish_fountain_vacuole",
            Self::FishParallelStream => "fish_parallel_stream",
            Self::ClassicBoidsBaseline => "classic_boids_baseline",
        }
    }

    /// Human-readable display title.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StarlingMurmurationRibbon => "Starling Murmuration Ribbon",
            Self::StarlingTurnWaveIsm => "Starling ISM Turn Wave",
            Self::FalconPredatorSplit => "Falcon Predator Split",
            Self::FishMillingTorus => "Fish Milling Torus",
            Self::FishFountainVacuole => "Fish Fountain Vacuole",
            Self::FishParallelStream => "Fish Parallel Stream",
            Self::ClassicBoidsBaseline => "Classic Boids Baseline",
        }
    }

    /// Physical domain (air vs. ocean).
    #[must_use]
    pub const fn domain(self) -> DomainKind {
        match self {
            Self::StarlingMurmurationRibbon
            | Self::StarlingTurnWaveIsm
            | Self::FalconPredatorSplit
            | Self::ClassicBoidsBaseline => DomainKind::Avian,
            Self::FishMillingTorus | Self::FishFountainVacuole | Self::FishParallelStream => {
                DomainKind::Aquatic
            }
        }
    }

    /// Parses a preset from its identifier or short alias.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        let lower = id.trim().to_ascii_lowercase();
        match lower.as_str() {
            "1" | "starling" | "murmuration" | "starling_murmuration_ribbon" => {
                Some(Self::StarlingMurmurationRibbon)
            }
            "2" | "ism" | "turn_wave" | "starling_turn_wave_ism" => Some(Self::StarlingTurnWaveIsm),
            "3" | "falcon" | "split" | "falcon_predator_split" => Some(Self::FalconPredatorSplit),
            "4" | "torus" | "baitball" | "fish_milling_torus" => Some(Self::FishMillingTorus),
            "5" | "fountain" | "vacuole" | "fish_fountain_vacuole" => {
                Some(Self::FishFountainVacuole)
            }
            "6" | "stream" | "parallel" | "fish_parallel_stream" => Some(Self::FishParallelStream),
            "7" | "boids" | "classic" | "classic_boids_baseline" => {
                Some(Self::ClassicBoidsBaseline)
            }
            _ => None,
        }
    }

    /// Default tuned biological parameters for this preset.
    #[must_use]
    pub fn default_params(self) -> FlockParams {
        defaults::params_for(self)
    }
}

/// Complete physical and behavioral parameters driving [`crate::FlockWorld`].
#[derive(Debug, Clone, PartialEq)]
pub struct FlockParams {
    /// Neighbor selection rule.
    pub interaction: InteractionMode,
    /// Minimum allowed speed (m/s).
    pub speed_min: f32,
    /// Preferred cruise speed (m/s).
    pub speed_cruise: f32,
    /// Maximum allowed speed (m/s).
    pub speed_max: f32,
    /// Speed relaxation timescale toward cruise speed (s).
    pub speed_relax_s: f32,
    /// Short-range separation radius (m).
    pub sep_radius_m: f32,
    /// Alignment interaction radius (m) for metric models.
    pub align_radius_m: f32,
    /// Cohesion interaction radius (m) for metric models.
    pub cohesion_radius_m: f32,
    /// Repulsion / separation weight.
    pub sep_weight: f32,
    /// Alignment / orientation weight.
    pub align_weight: f32,
    /// Cohesion / attraction weight.
    pub cohesion_weight: f32,
    /// Cosine of half visual field angle (`-1.0` = full 360°, `-0.866` = 300°).
    pub fov_cos: f32,
    /// Maximum angular turn rate (rad/s) for bounded-turn models.
    pub max_turn_rate_rad_s: f32,
    /// Maximum linear steering acceleration (m/s²).
    pub max_accel_mps2: f32,
    /// Inertial Spin Model generalized inertia `chi`.
    pub ism_inertia: f32,
    /// Inertial Spin Model rotational damping `eta`.
    pub ism_damping: f32,
    /// Inertial Spin Model alignment coupling `J`.
    pub ism_align_j: f32,
    /// Banking roll sensitivity to lateral centripetal acceleration.
    pub bank_gain: f32,
    /// Roll angle relaxation rate (1/s).
    pub bank_response: f32,
    /// Aerodynamic lift coupling scale (StarDisplay-inspired).
    pub lift_gain: f32,
    /// Induced drag penalty when banking sharply.
    pub drag_coeff: f32,
    /// Elliptic roost / pelagic containment center in local frame (m).
    pub boundary_center: Vec3,
    /// Half-extents `(x, y, z)` of soft containment region (m).
    pub boundary_half_extents: Vec3,
    /// Restoring force weight outside containment.
    pub boundary_weight: f32,
    /// Preferred milling torus major radius (m); zero disables torus bias.
    pub torus_radius_m: f32,
    /// Vertical thickness half-band of pelagic torus or layer (m).
    pub torus_band_m: f32,
    /// Tangential swirl drive strength (for milling initialization/maintenance).
    pub torus_swirl_weight: f32,
    /// Enables Calovi burst-and-coast speed modulation.
    pub burst_coast_enabled: bool,
    /// Mean burst-and-coast cycle period (s).
    pub burst_period_s: f32,
    /// Filella dipolar hydrodynamic alignment strength.
    pub dipolar_weight: f32,
    /// Active predator behavior mode.
    pub predator_mode: PredatorMode,
    /// Distance at which agents sense and evade the predator (m).
    pub predator_detect_radius_m: f32,
    /// Predator evasion acceleration weight.
    pub predator_avoid_weight: f32,
    /// Nominal predator speed (m/s).
    pub predator_speed_mps: f32,
    /// Deterministic angular noise amplitude.
    pub noise_strength: f32,
    /// Enables localized flank turn-initiation pulse for ISM wave demos.
    pub wave_pulse_enabled: bool,
    /// Default uniform spatial-hash cell size (m).
    pub cell_size_m: f32,
    /// Warmup steps run automatically on creation to reach mature morphology.
    pub warmup_steps: usize,
    /// Fixed warmup timestep (s).
    pub warmup_dt_s: f32,
}
