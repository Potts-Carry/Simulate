//! Additional benchmark schema structs for turbine-powered and transport-category
//! test cards (`static_thrust`, `landing_points`, `descent_points`).

use serde::{Deserialize, Serialize};

use crate::PackError;
use crate::calibration::CALIBRATION_SUITE_ASSET;

/// Static full-throttle (or rated-throttle) ground thrust runup check for turbines.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StaticThrustBenchmark {
    /// Field pressure altitude (`ft`).
    pub pressure_alt_ft: f64,
    /// Deviation from ISA temperature (`°C`).
    #[serde(default)]
    pub isa_dev_c: f64,
    /// Normalized throttle lever position `[0.0, 1.0]`.
    #[serde(default = "default_one")]
    pub throttle_norm: f64,
    /// Minimum acceptable static thrust (`lbf`).
    pub min_thrust_lbf: f64,
    /// Maximum acceptable static thrust (`lbf`).
    pub max_thrust_lbf: f64,
    /// When `true`, compares average thrust per engine; otherwise total thrust.
    #[serde(default = "default_true")]
    pub per_engine: bool,
    /// Optional minimum acceptable fan speed (`N1`, %).
    #[serde(default)]
    pub min_n1_pct: Option<f64>,
    /// Optional maximum acceptable fan speed (`N1`, %).
    #[serde(default)]
    pub max_n1_pct: Option<f64>,
}

/// Dry-runway landing-distance benchmark from a screen height to a full stop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LandingBenchmark {
    /// Human-readable condition label.
    pub label: String,
    /// Field pressure altitude (`ft`).
    pub pressure_alt_ft: f64,
    /// Deviation from ISA temperature (`°C`).
    #[serde(default)]
    pub isa_dev_c: f64,
    /// Aircraft gross mass (`kg`).
    pub gross_mass_kg: f64,
    /// Normalized landing flap setting `[0.0, 1.0]`.
    pub flap_norm: f64,
    /// Approach reference speed (`KCAS`) flown across the screen.
    pub vref_kcas: f64,
    /// Screen height (`ft`) above the runway where distance measurement begins.
    #[serde(default = "default_screen_ft")]
    pub screen_ft: f64,
    /// Delay (`s`) after touchdown before wheel brakes and speed brakes engage.
    #[serde(default = "default_one")]
    pub brake_delay_s: f64,
    /// Whether speed brakes / spoilers deploy after touchdown.
    #[serde(default = "default_true")]
    pub use_speed_brakes: bool,
    /// Published total landing distance from screen height to stop (`ft`).
    pub target_total_ft: f64,
    /// Optional target CG as fuselage station (`in`).
    #[serde(default)]
    pub cg_fs_in: Option<f64>,
}

/// Steady descent-rate benchmark at a CAS/Mach schedule and optional speed brakes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DescentBenchmark {
    /// Human-readable condition label.
    pub label: String,
    /// Mid-point pressure altitude (`ft`) where descent rate is measured.
    pub pressure_alt_ft: f64,
    /// Deviation from ISA temperature (`°C`).
    #[serde(default)]
    pub isa_dev_c: f64,
    /// Aircraft gross mass (`kg`).
    pub gross_mass_kg: f64,
    /// Commanded calibrated descent airspeed (`KCAS`).
    pub descent_kcas: f64,
    /// Optional Mach cap defining a Mach/CAS crossover schedule.
    #[serde(default)]
    pub descent_mach: Option<f64>,
    /// Normalized throttle lever position `[0.0, 1.0]` (`0.0` for idle descent).
    #[serde(default)]
    pub throttle_norm: f64,
    /// Normalized speed-brake deployment `[0.0, 1.0]`.
    #[serde(default)]
    pub speed_brake_norm: f64,
    /// Target sink rate (`ft/min`, positive downward). For turbines this is the
    /// steady true-height (geometric) sink rate on the `(descent_kcas, descent_mach)`
    /// schedule (`(-dH_e/dt) / (1 + (V/g) dV/dh)`).
    pub target_fpm: f64,
    /// When `true`, grades `sim_fpm >= target_fpm - tol` instead of two-sided.
    #[serde(default)]
    pub min_fpm_only: bool,
}

const fn default_one() -> f64 {
    1.0
}

const fn default_true() -> bool {
    true
}

const fn default_screen_ft() -> f64 {
    50.0
}

fn opt_in(val: Option<f64>, lo: f64, hi: f64) -> bool {
    val.is_none_or(|v| v.is_finite() && (lo..=hi).contains(&v))
}

fn opt_pos(val: Option<f64>) -> bool {
    val.is_none_or(|v| v.is_finite() && v > 0.0)
}

fn opt_mach(val: Option<f64>) -> bool {
    val.is_none_or(|v| v.is_finite() && v > 0.0 && v < 1.0)
}

fn opt_n1(val: Option<f64>) -> bool {
    val.is_none_or(|v| v.is_finite() && v > 0.0 && v <= 120.0)
}

fn valid_isa_dev(isa_dev_c: f64) -> bool {
    isa_dev_c.is_finite() && (-100.0..=100.0).contains(&isa_dev_c)
}

/// Validates the jet-specific benchmark sections.
pub(super) fn validate_jet_points(
    static_thrust: Option<&StaticThrustBenchmark>,
    landings: &[LandingBenchmark],
    descents: &[DescentBenchmark],
) -> Result<(), PackError> {
    if let Some(st) = static_thrust
        && (!st.pressure_alt_ft.is_finite()
            || !valid_isa_dev(st.isa_dev_c)
            || !st.min_thrust_lbf.is_finite()
            || !st.max_thrust_lbf.is_finite()
            || st.min_thrust_lbf <= 0.0
            || st.max_thrust_lbf < st.min_thrust_lbf
            || !(0.0..=1.0).contains(&st.throttle_norm)
            || !opt_n1(st.min_n1_pct)
            || !opt_n1(st.max_n1_pct)
            || match (st.min_n1_pct, st.max_n1_pct) {
                (Some(lo), Some(hi)) => hi < lo,
                _ => false,
            })
    {
        return Err(invalid(
            "static_thrust altitude, ISA dev, bounds, throttle, or N1 limits are invalid",
        ));
    }
    for l in landings {
        if !l.pressure_alt_ft.is_finite()
            || !valid_isa_dev(l.isa_dev_c)
            || !l.gross_mass_kg.is_finite()
            || l.gross_mass_kg <= 0.0
            || !(0.0..=1.0).contains(&l.flap_norm)
            || !l.vref_kcas.is_finite()
            || l.vref_kcas <= 0.0
            || !l.screen_ft.is_finite()
            || l.screen_ft <= 0.0
            || !l.target_total_ft.is_finite()
            || l.target_total_ft <= 0.0
            || !l.brake_delay_s.is_finite()
            || l.brake_delay_s < 0.0
            || !l.cg_fs_in.is_none_or(f64::is_finite)
        {
            return Err(invalid("landing benchmark has invalid parameters"));
        }
    }
    for d in descents {
        if !d.pressure_alt_ft.is_finite()
            || !valid_isa_dev(d.isa_dev_c)
            || !d.gross_mass_kg.is_finite()
            || d.gross_mass_kg <= 0.0
            || !d.descent_kcas.is_finite()
            || d.descent_kcas <= 0.0
            || !opt_mach(d.descent_mach)
            || !d.target_fpm.is_finite()
            || d.target_fpm <= 0.0
            || !(0.0..=1.0).contains(&d.throttle_norm)
            || !(0.0..=1.0).contains(&d.speed_brake_norm)
        {
            return Err(invalid("descent benchmark has invalid parameters"));
        }
    }
    Ok(())
}

/// Validates extended fields on tolerances, climb, cruise, and takeoff benchmarks.
pub(super) fn validate_extended_points(
    tol: &crate::calibration::schema::CalibrationTolerances,
    climbs: &[crate::calibration::schema::ClimbBenchmark],
    cruises: &[crate::calibration::schema::CruiseBenchmark],
    takeoffs: &[crate::calibration::schema::TakeoffBenchmark],
) -> Result<(), PackError> {
    if !tol.takeoff_pct.is_finite()
        || tol.takeoff_pct <= 0.0
        || !opt_pos(tol.cruise_pph)
        || !opt_pos(tol.landing_pct)
        || !opt_pos(tol.descent_fpm)
    {
        return Err(invalid("extended tolerances must be finite and > 0"));
    }
    for c in climbs {
        if !opt_mach(c.climb_mach)
            || !opt_in(c.throttle_norm, 0.0, 1.0)
            || !opt_n1(c.target_n1_pct)
            || !(0.0..=1.0).contains(&c.flap_norm)
            || !valid_isa_dev(c.isa_dev_c)
            || !c.target_gradient_pct.is_none_or(f64::is_finite)
            || !opt_pos(c.target_map_inhg)
        {
            return Err(invalid("climb benchmark has invalid extended parameters"));
        }
    }
    for cr in cruises {
        if !opt_in(cr.fixed_throttle, 0.0, 1.0)
            || !opt_mach(cr.target_mach)
            || !opt_pos(cr.max_kcas)
            || !opt_n1(cr.target_n1_pct)
            || !opt_pos(cr.target_pph)
            || !valid_isa_dev(cr.isa_dev_c)
            || !opt_pos(cr.target_rpm)
            || !opt_pos(cr.target_pct_bhp)
            || !opt_pos(cr.target_gph)
            || !opt_pos(cr.target_map_inhg)
        {
            return Err(invalid("cruise benchmark has invalid extended parameters"));
        }
    }
    for t in takeoffs {
        if !t.pressure_alt_ft.is_finite()
            || !t.gross_mass_kg.is_finite()
            || t.gross_mass_kg <= 0.0
            || !(0.0..=1.0).contains(&t.flap_norm)
            || !t.lift_off_kcas.is_finite()
            || t.lift_off_kcas <= 0.0
            || !t.obstacle_kcas.is_finite()
            || t.obstacle_kcas <= 0.0
            || !t.target_ground_roll_ft.is_finite()
            || t.target_ground_roll_ft <= 0.0
            || !t.target_total_50ft_ft.is_finite()
            || t.target_total_50ft_ft <= 0.0
            || !t.screen_ft.is_finite()
            || t.screen_ft <= 0.0
            || !valid_isa_dev(t.isa_dev_c)
            || !opt_in(t.throttle_norm, 0.0, 1.0)
            || !opt_pos(t.engines_inoperative_after_kcas)
            || !t.cg_fs_in.is_none_or(f64::is_finite)
        {
            return Err(invalid("takeoff benchmark has invalid parameters"));
        }
    }
    Ok(())
}

fn invalid(detail: &str) -> PackError {
    PackError::InvalidCalibration {
        path: CALIBRATION_SUITE_ASSET.to_owned(),
        detail: detail.to_owned(),
    }
}

/// Operational kind of a single segment in a [`MissionProfileSpec`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissionSegmentKind {
    /// Ground warmup, taxi, and takeoff roll.
    WarmupTakeoff,
    /// Climb from the current altitude to `target_alt_ft` at $V_Y(h)$.
    Climb,
    /// Level cruise at `target_alt_ft` for `distance_nm` (or solved action radius).
    Cruise,
    /// High-power penetration or low-level dash at `target_alt_ft`.
    Dash,
    /// Mid-mission expendable / cargo / store release at `target_alt_ft`.
    PayloadDrop,
    /// On-station endurance loiter at `target_alt_ft` for `duration_min`.
    Loiter,
    /// Controlled descent to `target_alt_ft`.
    Descent,
    /// Terminal IFR / VFR holding reserve at `target_alt_ft` for `duration_min`.
    Reserve,
}

/// Specification of one segment in a [`MissionProfileSpec`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MissionSegmentSpec {
    /// Segment identifier (e.g. `"outbound_hi_cruise"`, `"target_drop"`).
    pub id: String,
    /// Segment kind.
    pub kind: MissionSegmentKind,
    /// Operating or target pressure altitude (`ft`).
    pub target_alt_ft: f64,
    /// Fixed segment ground/air distance (`NM`), when applicable.
    #[serde(default)]
    pub distance_nm: f64,
    /// Fixed segment duration (`min`), when applicable.
    #[serde(default)]
    pub duration_min: f64,
    /// Throttle setting (`[0.0, 1.0]`).
    #[serde(default = "default_throttle")]
    pub throttle_norm: f64,
    /// Explicit payload mass (`kg`) released during a [`MissionSegmentKind::PayloadDrop`].
    #[serde(default)]
    pub drop_mass_kg: Option<f64>,
    /// Fraction (`[0.0, 1.0]`) of initial payload released during a [`MissionSegmentKind::PayloadDrop`].
    #[serde(default)]
    pub drop_fraction: Option<f64>,
    /// Parasite drag change $\Delta C_{D0}$ applied from this segment onward.
    #[serde(default)]
    pub delta_cd0: f64,
    /// Whether this segment scales with the solved mission Action Radius $R_{\text{action}}$.
    #[serde(default)]
    pub is_radius_leg: bool,
}

const fn default_throttle() -> f64 {
    0.75
}

/// Complete multi-segment mission profile specification for flight manual compilation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MissionProfileSpec {
    /// Profile identifier (e.g. `"hi_lo_drop_lo_hi"`).
    pub id: String,
    /// Human-readable profile title.
    pub name: String,
    /// Engineering description of the altitude/drop profile.
    pub description: String,
    /// Optional override for initial payload mass (`kg`).
    #[serde(default)]
    pub initial_payload_kg: Option<f64>,
    /// Optional override for initial usable fuel mass (`kg`).
    #[serde(default)]
    pub initial_fuel_kg: Option<f64>,
    /// When `true`, solves for the maximum Action Radius (`NM`) on `is_radius_leg` segments.
    #[serde(default)]
    pub solve_action_radius: bool,
    /// Ordered mission segments from warmup to reserve.
    pub segments: Vec<MissionSegmentSpec>,
}
