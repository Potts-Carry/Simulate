//! Closed-loop steady descent-rate solver supporting CAS/Mach crossover
//! schedules, non-standard days, and optional speed-brake deployment.

use jsbsim::Fdm;

use crate::PackError;
use crate::calibration::atmosphere::{
    apply_atmosphere, energy_height_ft, ktas_from_kcas, schedule_accel_factor, schedule_kcas,
    verify_atmosphere,
};
use crate::calibration::cruise::{configure_mass_and_overrides, fdm_err, set_if_exists};
use crate::calibration::jet_results::DescentResult;
use crate::calibration::jet_schema::DescentBenchmark;
use crate::calibration::solver::{DT_S, FPS_PER_KT, ParameterOverrides};
use crate::calibration::turbine::{prepare_engines, set_live_throttle};

/// Total simulation duration for a descent sample (60 s).
const DESCENT_STEPS: u32 = 7_200;
/// Start of the steady-state averaging window (45 s).
const DESCENT_WINDOW_START: u32 = 5_400;

/// Flies `bench` holding the scheduled descent speed and measures steady sink
/// rate (`ft/min`, positive downward) from energy height.
pub(super) fn solve_descent(
    fdm: &mut Fdm,
    bench: &DescentBenchmark,
    tol_fpm: f64,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
) -> Result<DescentResult, PackError> {
    configure_mass_and_overrides(fdm, bench.gross_mass_kg, base_non_payload_lbs, overrides)?;
    let target_kcas = schedule_kcas(
        bench.descent_kcas,
        bench.descent_mach,
        bench.pressure_alt_ft,
    );
    let init_ktas = ktas_from_kcas(target_kcas, bench.pressure_alt_ft, bench.isa_dev_c);
    for (prop, val) in [
        ("ic/h-sl-ft", bench.pressure_alt_ft + 1_500.0),
        ("ic/terrain-elevation-ft", -2_000.0),
        ("ic/vt-fps", init_ktas * FPS_PER_KT),
        ("ic/alpha-deg", 1.5),
        ("ic/theta-deg", -4.0),
        ("ic/beta-deg", 0.0),
    ] {
        fdm.set_property(prop, val).map_err(fdm_err)?;
    }
    set_if_exists(fdm, "fcs/flap-cmd-norm", 0.0)?;
    set_if_exists(fdm, "fcs/flap-pos-norm", 0.0)?;
    set_if_exists(fdm, "gear/gear-cmd-norm", 0.0)?;
    set_if_exists(fdm, "gear/gear-pos-norm", 0.0)?;
    set_if_exists(fdm, "fcs/speedbrake-cmd-norm", bench.speed_brake_norm)?;
    set_if_exists(fdm, "fcs/speedbrake-pos-norm", bench.speed_brake_norm)?;
    let turbine = prepare_engines(fdm, bench.throttle_norm, 0)?;
    apply_atmosphere(fdm, bench.pressure_alt_ft, bench.isa_dev_c)?;
    fdm.run_ic().map_err(fdm_err)?;
    verify_atmosphere(fdm, bench.pressure_alt_ft, bench.isa_dev_c)?;

    let (sim_kcas, sim_mach, sim_fpm, _actual_h_sink_fpm) = fly_descent_hold(fdm, bench, turbine)?;
    let residual_fpm = sim_fpm - bench.target_fpm;
    let passed = if bench.min_fpm_only {
        sim_fpm >= bench.target_fpm - tol_fpm
    } else {
        residual_fpm.abs() <= tol_fpm
    };
    Ok(DescentResult {
        label: bench.label.clone(),
        pressure_alt_ft: bench.pressure_alt_ft,
        sim_kcas,
        sim_mach,
        sim_fpm,
        target_fpm: bench.target_fpm,
        residual_fpm,
        passed,
    })
}

fn fly_descent_hold(
    fdm: &mut Fdm,
    bench: &DescentBenchmark,
    turbine: bool,
) -> Result<(f64, f64, f64, f64), PackError> {
    let mut prev_vc = fdm.get_property("velocities/vc-kts").map_err(fdm_err)?;
    let mut int_err = 0.0_f64;
    let mut h_start = 0.0_f64;
    let mut h_geom_start = 0.0_f64;
    let (mut vc_sum, mut mach_sum) = (0.0_f64, 0.0_f64);
    let mut samples = 0_u32;
    for step in 0..DESCENT_STEPS {
        let vc = fdm.get_property("velocities/vc-kts").map_err(fdm_err)?;
        let vdot = (vc - prev_vc) / DT_S;
        prev_vc = vc;
        let target_kcas = if bench.descent_mach.is_some() {
            let p_alt = fdm
                .get_property("atmosphere/pressure-altitude")
                .map_err(fdm_err)?;
            schedule_kcas(bench.descent_kcas, bench.descent_mach, p_alt)
        } else {
            bench.descent_kcas
        };
        let err = vc - target_kcas;
        int_err = (int_err + err * DT_S).clamp(-250.0, 250.0);
        let theta = fdm.get_property("attitude/theta-rad").map_err(fdm_err)?;
        let q = fdm.get_property("velocities/q-rad_sec").map_err(fdm_err)?;
        let wanted_theta =
            (-0.08 + 0.008 * err + 0.002 * int_err + 0.004 * vdot).clamp(-0.45, 0.20);
        let nose_up = ((wanted_theta - theta) * 2.5 - 1.2 * q).clamp(-1.0, 1.0);
        step_descent_frame(fdm, bench, nose_up)?;
        if step == DESCENT_WINDOW_START {
            h_start = energy_height_ft(fdm)?;
            h_geom_start = fdm.get_property("position/h-sl-ft").map_err(fdm_err)?;
        }
        if step > DESCENT_WINDOW_START {
            vc_sum += fdm.get_property("velocities/vc-kts").map_err(fdm_err)?;
            mach_sum += fdm.get_property("velocities/mach").map_err(fdm_err)?;
            samples = samples.wrapping_add(1);
        }
    }
    let h_end = energy_height_ft(fdm)?;
    let h_geom_end = fdm.get_property("position/h-sl-ft").map_err(fdm_err)?;
    let n = f64::from(samples.max(1));
    let energy_sink_fpm = ((h_start - h_end) / (n * DT_S)) * 60.0;
    let sink_fpm = if turbine {
        // Divide by 1 + (V/g)*dV/dh along the descent schedule to convert energy-height
        // sink rate to true-height sink rate -dh/dt. Applied only to turbines; see
        // integrate_climb_hold in solver.rs for the existing propeller cards.
        energy_sink_fpm
            / schedule_accel_factor(
                bench.descent_kcas,
                bench.descent_mach,
                bench.pressure_alt_ft,
                bench.isa_dev_c,
                false,
            )
    } else {
        energy_sink_fpm
    };
    let actual_h_sink_fpm = ((h_geom_start - h_geom_end) / (n * DT_S)) * 60.0;
    Ok((vc_sum / n, mach_sum / n, sink_fpm, actual_h_sink_fpm))
}

fn step_descent_frame(
    fdm: &mut Fdm,
    bench: &DescentBenchmark,
    nose_up: f64,
) -> Result<(), PackError> {
    let phi = fdm.get_property("attitude/phi-rad").map_err(fdm_err)?;
    let p = fdm.get_property("velocities/p-rad_sec").map_err(fdm_err)?;
    let beta = fdm.get_property("aero/beta-rad").map_err(fdm_err)?;
    let r = fdm.get_property("velocities/r-rad_sec").map_err(fdm_err)?;
    fdm.set_property("fcs/elevator-cmd-norm", -nose_up)
        .map_err(fdm_err)?;
    fdm.set_property(
        "fcs/aileron-cmd-norm",
        (-2.0 * phi - 0.5 * p).clamp(-1.0, 1.0),
    )
    .map_err(fdm_err)?;
    fdm.set_property(
        "fcs/rudder-cmd-norm",
        (-1.5 * beta + 0.4 * r).clamp(-1.0, 1.0),
    )
    .map_err(fdm_err)?;
    set_if_exists(fdm, "fcs/speedbrake-cmd-norm", bench.speed_brake_norm)?;
    set_if_exists(fdm, "fcs/speedbrake-pos-norm", bench.speed_brake_norm)?;
    set_live_throttle(fdm, bench.throttle_norm, 0)?;
    let _keep = fdm.run().map_err(fdm_err)?;
    Ok(())
}

#[cfg(test)]
mod tests;
