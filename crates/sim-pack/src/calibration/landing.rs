//! Closed-loop dry-runway landing-distance solver: stabilized 3° approach
//! from above the screen height, idle flare to touchdown, optional speed-brake
//! deployment, and full wheel braking to a stop.

use jsbsim::Fdm;

use crate::PackError;
use crate::calibration::atmosphere::{apply_atmosphere, ktas_from_kcas, verify_atmosphere};
use crate::calibration::cruise::{fdm_err, get_opt, set_if_exists};
use crate::calibration::jet_results::LandingResult;
use crate::calibration::jet_schema::LandingBenchmark;
use crate::calibration::loading::{CgTarget, load_point};
use crate::calibration::solver::{DT_S, FPS_PER_KT, ParameterOverrides};
use crate::calibration::turbine::{SpeedThrottleHold, prepare_engines, set_live_throttle};

/// Maximum number of wheel stations probed for weight-on-wheels and rest height.
const MAX_GEAR_UNITS: usize = 16;
/// Maximum simulation steps before reporting a landing failed to stop.
const MAX_LAND_STEPS: u32 = 24_000;
/// Starting height above the runway (ft) for approach stabilization.
const APPROACH_START_FT: f64 = 550.0;
/// Standard stabilized approach path angle below the horizon (rad).
const APPROACH_RAD: f64 = 0.052_359_88;
/// Wheel height above ground (ft) where thrust closes to idle.
const IDLE_HEIGHT_FT: f64 = 20.0;
/// Wheel height above ground (ft) where the pilot initiates the flare.
const FLARE_HEIGHT_FT: f64 = 12.0;
/// Ground speed (ft/s) treated as stopped.
const STOPPED_FPS: f64 = 0.5;

/// Flies `bench` from stabilized approach through full stop and grades total
/// distance against `tolerance_pct` of target.
pub(super) fn solve_landing(
    fdm: &mut Fdm,
    bench: &LandingBenchmark,
    tolerance_pct: f64,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
    cg: Option<CgTarget<'_>>,
) -> Result<LandingResult, PackError> {
    let flown_cg_fs_in = load_point(
        fdm,
        bench.gross_mass_kg,
        base_non_payload_lbs,
        overrides,
        cg,
    )?;
    let rest_ft = landing_rest_height_ft(fdm)?;
    let start_h = bench.pressure_alt_ft + rest_ft + APPROACH_START_FT;
    let init_ktas = ktas_from_kcas(bench.vref_kcas, start_h, bench.isa_dev_c);
    for (prop, val) in [
        ("ic/terrain-elevation-ft", bench.pressure_alt_ft),
        ("ic/h-sl-ft", start_h),
        ("ic/vt-fps", init_ktas * FPS_PER_KT),
        ("ic/alpha-deg", 3.0),
        ("ic/theta-deg", 0.0),
        ("ic/beta-deg", 0.0),
    ] {
        fdm.set_property(prop, val).map_err(fdm_err)?;
    }
    set_if_exists(fdm, "fcs/flap-cmd-norm", bench.flap_norm)?;
    set_if_exists(fdm, "fcs/flap-pos-norm", bench.flap_norm)?;
    set_if_exists(fdm, "gear/gear-cmd-norm", 1.0)?;
    set_if_exists(fdm, "gear/gear-pos-norm", 1.0)?;
    prepare_engines(fdm, 0.35, 0)?;
    apply_atmosphere(fdm, bench.pressure_alt_ft, bench.isa_dev_c)?;
    fdm.run_ic().map_err(fdm_err)?;
    verify_atmosphere(fdm, bench.pressure_alt_ft, bench.isa_dev_c)?;

    let (sim_air_ft, sim_total_ft, sim_touchdown_kcas) = fly_landing(fdm, bench, rest_ft)?;
    let allowed = bench.target_total_ft * tolerance_pct / 100.0;
    Ok(LandingResult {
        label: bench.label.clone(),
        pressure_alt_ft: bench.pressure_alt_ft,
        screen_ft: bench.screen_ft,
        sim_air_ft,
        sim_total_ft,
        target_total_ft: bench.target_total_ft,
        sim_touchdown_kcas,
        flown_cg_fs_in,
        passed: (sim_total_ft - bench.target_total_ft).abs() <= allowed,
    })
}

fn fly_landing(
    fdm: &mut Fdm,
    bench: &LandingBenchmark,
    rest_ft: f64,
) -> Result<(f64, f64, f64), PackError> {
    let mut speed_hold = SpeedThrottleHold::new(0.35);
    let mut screen_seen = false;
    let mut total_ft = 0.0_f64;
    let mut air_ft = None;
    let mut td_kcas = 0.0_f64;
    let mut on_ground_s = 0.0_f64;
    let mut idle_cut = false;
    for _ in 0..MAX_LAND_STEPS {
        let agl = fdm.get_property("position/h-agl-ft").map_err(fdm_err)? - rest_ft;
        let vg = fdm.get_property("velocities/vg-fps").map_err(fdm_err)?;
        let vc = fdm.get_property("velocities/vc-kts").map_err(fdm_err)?;
        let grounded = on_ground(fdm)?;
        if !screen_seen && agl <= bench.screen_ft {
            screen_seen = true;
        }
        if grounded && air_ft.is_none() {
            air_ft = Some(total_ft);
            td_kcas = vc;
            idle_cut = true;
        }
        if agl <= IDLE_HEIGHT_FT {
            idle_cut = true;
        }
        let thr = if idle_cut {
            0.0
        } else {
            speed_hold.step(fdm, None, Some(bench.vref_kcas))?
        };
        let braking = if grounded {
            on_ground_s += DT_S;
            on_ground_s >= bench.brake_delay_s
        } else {
            false
        };
        step_landing_frame(fdm, thr, agl, grounded, braking, bench.use_speed_brakes)?;
        if screen_seen {
            total_ft += vg.max(0.0) * DT_S;
        }
        if braking && vg < STOPPED_FPS {
            return Ok((air_ft.unwrap_or(0.0), total_ft, td_kcas));
        }
    }
    Err(PackError::CalibrationRun {
        detail: format!("{}: landing did not stop", bench.label),
    })
}

fn step_landing_frame(
    fdm: &mut Fdm,
    throttle: f64,
    wheel_agl_ft: f64,
    grounded: bool,
    braking: bool,
    use_speed_brakes: bool,
) -> Result<(), PackError> {
    let theta = fdm.get_property("attitude/theta-rad").map_err(fdm_err)?;
    let q = fdm.get_property("velocities/q-rad_sec").map_err(fdm_err)?;
    let h_dot = fdm.get_property("velocities/h-dot-fps").map_err(fdm_err)?;
    let vg = fdm
        .get_property("velocities/vg-fps")
        .map_err(fdm_err)?
        .max(20.0);
    let wanted_theta = if grounded {
        -0.02
    } else if wheel_agl_ft <= FLARE_HEIGHT_FT {
        0.04
    } else {
        let target_vs = -vg * APPROACH_RAD.sin();
        (0.03 + 0.015 * (target_vs - h_dot)).clamp(-0.08, 0.14)
    };
    let nose_up = ((wanted_theta - theta) * 3.0 - 1.2 * q).clamp(-1.0, 1.0);
    let phi = fdm.get_property("attitude/phi-rad").map_err(fdm_err)?;
    let p = fdm.get_property("velocities/p-rad_sec").map_err(fdm_err)?;
    let r = fdm.get_property("velocities/r-rad_sec").map_err(fdm_err)?;
    let psi_err = fdm.get_property("attitude/psi-rad").map_err(fdm_err)?;
    let psi_err = psi_err.sin().atan2(psi_err.cos());
    let yaw_cmd = (2.0 * psi_err + 0.8 * r).clamp(-1.0, 1.0);
    fdm.set_property("fcs/elevator-cmd-norm", -nose_up)
        .map_err(fdm_err)?;
    fdm.set_property(
        "fcs/aileron-cmd-norm",
        (-2.0 * phi - 0.5 * p).clamp(-1.0, 1.0),
    )
    .map_err(fdm_err)?;
    fdm.set_property("fcs/rudder-cmd-norm", yaw_cmd)
        .map_err(fdm_err)?;
    set_if_exists(fdm, "fcs/steer-cmd-norm", -yaw_cmd)?;
    let sb = if braking && use_speed_brakes {
        1.0
    } else {
        0.0
    };
    set_if_exists(fdm, "fcs/speedbrake-cmd-norm", sb)?;
    set_if_exists(fdm, "fcs/speedbrake-pos-norm", sb)?;
    let brake = if braking { 1.0 } else { 0.0 };
    set_if_exists(fdm, "fcs/left-brake-cmd-norm", brake)?;
    set_if_exists(fdm, "fcs/right-brake-cmd-norm", brake)?;
    set_live_throttle(fdm, throttle, 0)?;
    let _keep = fdm.run().map_err(fdm_err)?;
    Ok(())
}

fn on_ground(fdm: &mut Fdm) -> Result<bool, PackError> {
    for idx in 0..MAX_GEAR_UNITS {
        match get_opt(fdm, &format!("gear/unit[{idx}]/WOW"))? {
            Some(wow) if wow > 0.5 => return Ok(true),
            Some(_) => {}
            None => break,
        }
    }
    Ok(false)
}

fn landing_rest_height_ft(fdm: &mut Fdm) -> Result<f64, PackError> {
    let cg_z_in = get_opt(fdm, "inertia/cg-z-in")?.unwrap_or(0.0);
    let mut lowest_in = f64::INFINITY;
    for idx in 0..MAX_GEAR_UNITS {
        match get_opt(fdm, &format!("gear/unit[{idx}]/z-position"))? {
            Some(z) => lowest_in = lowest_in.min(z),
            None => break,
        }
    }
    if !lowest_in.is_finite() {
        return Err(PackError::CalibrationRun {
            detail: "landing test needs landing gear; the model declares none".to_owned(),
        });
    }
    Ok((cg_z_in - lowest_in) / 12.0)
}
