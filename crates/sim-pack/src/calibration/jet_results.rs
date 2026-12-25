//! Result types for turbine static thrust, landing distance, and descent-rate
//! benchmarks.

/// Simulated outcome of a static ground thrust runup check.
#[derive(Debug, Clone, Copy)]
pub struct StaticThrustResult {
    /// Simulated thrust (`lbf`, per engine if `per_engine` is true, else total).
    pub sim_thrust_lbf: f64,
    /// Minimum acceptable thrust (`lbf`).
    pub min_thrust_lbf: f64,
    /// Maximum acceptable thrust (`lbf`).
    pub max_thrust_lbf: f64,
    /// Simulated mean fan speed (`N1`, %), when published by the model.
    pub sim_n1_pct: Option<f64>,
    /// Whether thrust (and optional N1 bounds) passed.
    pub passed: bool,
}

/// Simulated outcome of one dry-runway landing-distance benchmark.
#[derive(Debug, Clone)]
pub struct LandingResult {
    /// Condition label from [`crate::LandingBenchmark`].
    pub label: String,
    /// Field pressure altitude (`ft`).
    pub pressure_alt_ft: f64,
    /// Screen height used (`ft`).
    pub screen_ft: f64,
    /// Simulated air distance from screen height to touchdown (`ft`).
    pub sim_air_ft: f64,
    /// Simulated total distance from screen height to full stop (`ft`).
    pub sim_total_ft: f64,
    /// Target total landing distance (`ft`).
    pub target_total_ft: f64,
    /// Calibrated airspeed at touchdown (`KCAS`).
    pub sim_touchdown_kcas: f64,
    /// Flown CG fuselage station (`in`), when requested.
    pub flown_cg_fs_in: Option<f64>,
    /// Whether `sim_total_ft` lies within the landing tolerance percentage.
    pub passed: bool,
}

/// Simulated outcome of one steady descent-rate benchmark.
#[derive(Debug, Clone)]
pub struct DescentResult {
    /// Condition label from [`crate::DescentBenchmark`].
    pub label: String,
    /// Pressure altitude (`ft`).
    pub pressure_alt_ft: f64,
    /// Settled calibrated descent airspeed (`KCAS`).
    pub sim_kcas: f64,
    /// Settled Mach number.
    pub sim_mach: f64,
    /// Simulated sink rate (`ft/min`, positive downward). True-height (geometric)
    /// sink rate along the `(descent_kcas, descent_mach)` schedule for turbines;
    /// uncorrected energy-height rate for propeller aircraft.
    pub sim_fpm: f64,
    /// Target sink rate (`ft/min`, positive downward).
    pub target_fpm: f64,
    /// Residual `sim_fpm - target_fpm` (`ft/min`).
    pub residual_fpm: f64,
    /// Whether the descent rate satisfied tolerance (two-sided or minimum-only).
    pub passed: bool,
}

use crate::calibration::results::{CalibrationReport, RawSuiteEvaluation};
use crate::calibration::schema::CalibrationSuite;

pub(super) fn build_report(suite: &CalibrationSuite, raw: RawSuiteEvaluation) -> CalibrationReport {
    let static_runup = match (&suite.static_runup, raw.static_rpm) {
        (Some(spec), Some((rpm, ok))) => Some((rpm, spec.min_rpm, spec.max_rpm, ok)),
        _ => None,
    };
    let stall_kcas_rmse_kt = rmse(raw.stalls.iter().map(|s| s.residual_kcas));
    let stall_kias_rmse_kt = rmse(raw.stalls.iter().filter_map(|s| s.residual_kias));
    let climb_rmse_fpm = rmse(raw.climbs.iter().map(|c| c.residual_fpm));
    let cruise_rmse_ktas = rmse(raw.cruises.iter().map(|c| c.residual_ktas));
    let cruise_rmse_gph = rmse(raw.cruises.iter().filter_map(|c| c.residual_gph));
    let cruise_rmse_pph = rmse(raw.cruises.iter().filter_map(|c| c.residual_pph));
    let descent_rmse_fpm = rmse(raw.descents.iter().map(|d| d.residual_fpm));
    let empirical_gs_rmse_kt = rmse(raw.empirical.iter().map(|e| e.residual_gs_kt));

    let all_passed = static_runup.is_none_or(|(_, _, _, ok)| ok)
        && raw.static_thrust.is_none_or(|st| st.passed)
        && raw.stalls.iter().all(|s| s.passed)
        && raw.climbs.iter().all(|c| c.passed)
        && raw.climb_times.iter().all(|c| c.passed)
        && raw.cruises.iter().all(|c| c.passed)
        && raw.empirical.iter().all(|e| e.passed)
        && raw.takeoffs.iter().all(|t| t.passed)
        && raw.landings.iter().all(|l| l.passed)
        && raw.descents.iter().all(|d| d.passed);

    CalibrationReport {
        type_designator: suite.type_designator.clone(),
        reference_document: suite.reference_document.clone(),
        tail_profile: suite.tail_profile.clone(),
        static_runup,
        static_thrust: raw.static_thrust,
        stalls: raw.stalls,
        climbs: raw.climbs,
        climb_times: raw.climb_times,
        cruises: raw.cruises,
        empirical_segments: raw.empirical,
        takeoffs: raw.takeoffs,
        landings: raw.landings,
        descents: raw.descents,
        stall_kcas_rmse_kt,
        stall_kias_rmse_kt,
        climb_rmse_fpm,
        cruise_rmse_ktas,
        cruise_rmse_gph,
        cruise_rmse_pph,
        descent_rmse_fpm,
        empirical_gs_rmse_kt,
        all_passed,
    }
}

fn rmse(iter: impl Iterator<Item = f64>) -> f64 {
    let mut sq = 0.0;
    let mut n = 0_u32;
    for v in iter {
        sq += v * v;
        n = n.wrapping_add(1);
    }
    if n == 0 {
        0.0
    } else {
        (sq / f64::from(n)).sqrt()
    }
}
