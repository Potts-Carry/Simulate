//! Closed-loop replay of recorded real-world flight segments.

use jsbsim::Fdm;

use crate::PackError;
use crate::calibration::cruise::{fly_level_cruise, get_opt, set_if_exists};
use crate::calibration::results::EmpiricalSegmentResult;
use crate::calibration::schema::{EmpiricalFlightSegment, EmpiricalSegmentMode};
use crate::calibration::solver::{POUNDS_PER_KG, ParameterOverrides, fly_steady_climb_kcas};

#[derive(Debug, Clone, Copy)]
pub(super) struct BaseEngineTuning {
    pub ve: Option<f64>,
    pub bsfc: Option<f64>,
    pub fric: Option<f64>,
}

pub(super) fn configure_mass_and_overrides(
    fdm: &mut Fdm,
    gross_mass_kg: f64,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
) -> Result<(), PackError> {
    let target_lbs = gross_mass_kg * POUNDS_PER_KG + overrides.extra_mass_lbs;
    let payload_lbs = (target_lbs - base_non_payload_lbs).max(0.0);
    set_if_exists(fdm, "inertia/pointmass-weight-lbs[0]", payload_lbs)
}

pub(super) fn capture_base_engine_tuning(fdm: &mut Fdm) -> Result<BaseEngineTuning, PackError> {
    Ok(BaseEngineTuning {
        ve: get_opt(fdm, "propulsion/engine[0]/volumetric-efficiency")?,
        bsfc: get_opt(fdm, "propulsion/engine[0]/bsfc-lbs_hphr")?,
        fric: get_opt(fdm, "propulsion/engine[0]/friction-hp")?,
    })
}

pub(super) fn apply_engine_overrides(
    fdm: &mut Fdm,
    base: BaseEngineTuning,
    overrides: ParameterOverrides,
) -> Result<(), PackError> {
    if let (Some(ve), Some(scale)) = (base.ve, overrides.volumetric_efficiency_scale) {
        set_if_exists(
            fdm,
            "propulsion/engine[0]/volumetric-efficiency",
            ve * scale,
        )?;
    }
    if let (Some(bsfc), Some(scale)) = (base.bsfc, overrides.bsfc_scale) {
        set_if_exists(fdm, "propulsion/engine[0]/bsfc-lbs_hphr", bsfc * scale)?;
    }
    if let (Some(fric), Some(delta)) = (base.fric, overrides.friction_hp_delta) {
        set_if_exists(
            fdm,
            "propulsion/engine[0]/friction-hp",
            (fric + delta).max(0.0),
        )?;
    }
    Ok(())
}

pub(super) fn restore_engine_tuning(
    fdm: &mut Fdm,
    base: BaseEngineTuning,
) -> Result<(), PackError> {
    apply_engine_overrides(
        fdm,
        base,
        ParameterOverrides {
            volumetric_efficiency_scale: Some(1.0),
            bsfc_scale: Some(1.0),
            friction_hp_delta: Some(0.0),
            extra_mass_lbs: 0.0,
        },
    )
}

pub(super) fn solve_empirical(
    fdm: &mut Fdm,
    seg: &EmpiricalFlightSegment,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
) -> Result<EmpiricalSegmentResult, PackError> {
    let seed_ktas = (seg.observed_gs_kt - seg.wind_along_track_kt).max(45.0);
    let (sim_ktas, sim_roc_fpm) = match seg.mode {
        EmpiricalSegmentMode::LevelCruiseRpm => {
            let ktas = fly_level_cruise(
                fdm,
                seg.pressure_alt_ft,
                seg.gross_mass_kg,
                Some(seg.command_setpoint),
                None,
                seed_ktas,
                base_non_payload_lbs,
                overrides,
                None,
            )?
            .ktas;
            (ktas, 0.0)
        }
        EmpiricalSegmentMode::LevelCruiseThrottle => {
            let ktas = fly_level_cruise(
                fdm,
                seg.pressure_alt_ft,
                seg.gross_mass_kg,
                None,
                Some(seg.command_setpoint),
                seed_ktas,
                base_non_payload_lbs,
                overrides,
                None,
            )?
            .ktas;
            (ktas, 0.0)
        }
        EmpiricalSegmentMode::FullThrottleClimbKcas => {
            let (_, ktas, fpm, _) = fly_steady_climb_kcas(
                fdm,
                seg.pressure_alt_ft,
                seg.gross_mass_kg,
                seg.command_setpoint,
                true,
                base_non_payload_lbs,
                overrides,
                None,
            )?;
            (ktas, fpm)
        }
    };
    let sim_gs_kt = sim_ktas + seg.wind_along_track_kt;
    let residual_gs_kt = sim_gs_kt - seg.observed_gs_kt;
    let residual_roc_fpm = seg.observed_roc_fpm.map(|obs| sim_roc_fpm - obs);
    let roc_ok = match (residual_roc_fpm, seg.roc_tolerance_fpm) {
        (Some(r), Some(tol)) => r.abs() <= tol,
        _ => true,
    };
    Ok(EmpiricalSegmentResult {
        segment_id: seg.segment_id.clone(),
        mode: seg.mode,
        pressure_alt_ft: seg.pressure_alt_ft,
        sim_gs_kt,
        observed_gs_kt: seg.observed_gs_kt,
        residual_gs_kt,
        sim_roc_fpm,
        observed_roc_fpm: seg.observed_roc_fpm,
        residual_roc_fpm,
        passed: residual_gs_kt.abs() <= seg.gs_tolerance_kt && roc_ok,
    })
}
