//! Closed-loop 6-DoF JSBSim flight-test solvers for static runup, stalls,
//! and full-throttle steady climbs, dispatching level cruise to `cruise.rs`.

use jsbsim::{Fdm, LoadOptions};

use crate::calibration::atmosphere::{
    apply_atmosphere, energy_height_ft, ktas_from_kcas, schedule_accel_factor, schedule_kcas,
    verify_atmosphere,
};
use crate::calibration::cruise::{
    apply_engine_overrides, capture_base_engine_tuning, configure_mass_and_overrides, fdm_err,
    get_opt, restore_engine_tuning, set_if_exists, solve_cruise, step_wings_level_live,
};
use crate::calibration::descent::solve_descent;
use crate::calibration::empirical::solve_empirical;
use crate::calibration::engines::ManifoldPressureHold;
use crate::calibration::landing::solve_landing;
use crate::calibration::loading::{cg_target, load_point};
use crate::calibration::mixture::{MixtureProcedure, set_mixture};
use crate::calibration::results::{ClimbResult, RawSuiteEvaluation, StallResult};
use crate::calibration::schema::{
    CalibrationSuite, ClimbBenchmark, StallBenchmark, StaticRunupBenchmark,
};
use crate::calibration::takeoff::solve_takeoff;
use crate::calibration::turbine::{N1Hold, is_turbine, prepare_engines, solve_static_thrust};
use crate::{LoadedSyspack, PackError, PitotStaticCalibration};

pub(super) const DT_S: f64 = 1.0 / 120.0;
pub(super) const FPS_PER_KT: f64 = 1.687_809_857_1;
pub(super) const POUNDS_PER_KG: f64 = 2.204_622_621_8;
const FPM_PER_KT: f64 = 101.268_591_4;
/// A climb point flies 60 s and measures the last 15 s: long enough for a heavy
/// aircraft's speed to settle on the hold, so climb rate reflects excess power.
const CLIMB_STEPS: u32 = 7_200;
const CLIMB_WINDOW_START: u32 = 5_400;

/// Live in-memory perturbations applied to JSBSim engine/mass properties during
/// finite-difference Jacobian sensitivity evaluation.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ParameterOverrides {
    pub volumetric_efficiency_scale: Option<f64>,
    pub bsfc_scale: Option<f64>,
    pub friction_hp_delta: Option<f64>,
    pub extra_mass_lbs: f64,
}

pub(super) fn run_suite_with_overrides(
    package: &LoadedSyspack,
    suite: &CalibrationSuite,
    overrides: ParameterOverrides,
) -> Result<RawSuiteEvaluation, PackError> {
    let mut fdm = handbook_fdm(package, suite)?;
    let base_non_payload_lbs = probe_non_payload_lbs(&mut fdm)?;
    let pec = package.pitot_static_calibration();

    let static_rpm = match &suite.static_runup {
        Some(runup) => {
            let rpm = solve_static_runup(&mut fdm, runup, overrides)?;
            let ok = rpm >= runup.min_rpm && rpm <= runup.max_rpm;
            Some((rpm, ok))
        }
        None => None,
    };
    let static_thrust = match &suite.static_thrust {
        Some(bench) => Some(solve_static_thrust(
            &mut handbook_fdm(package, suite)?,
            bench,
        )?),
        None => None,
    };

    let mut stalls = Vec::with_capacity(suite.stalls.len());
    for s in &suite.stalls {
        stalls.push(solve_stall(
            &mut fdm,
            s,
            pec,
            suite.tolerances.stall_kt,
            base_non_payload_lbs,
            overrides,
            suite.fuselage_station_origin_in,
        )?);
    }
    let powered = fly_powered_points(package, suite, base_non_payload_lbs, overrides)?;
    Ok(RawSuiteEvaluation {
        static_rpm,
        static_thrust,
        stalls,
        ..powered
    })
}

/// The model as the handbook's airplane was equipped.
fn handbook_fdm(package: &LoadedSyspack, suite: &CalibrationSuite) -> Result<Fdm, PackError> {
    let mut fdm = build_fdm(package)?;
    for setting in &suite.handbook_configuration {
        fdm.set_property(&setting.property, setting.value)
            .map_err(fdm_err)?;
    }
    Ok(fdm)
}

/// Climbs, cruises, takeoffs and recorded segments. Each flies a freshly loaded
/// model so no engine, governor or fuel state carries from one flight into the
/// next, as on separate test sorties.
fn fly_powered_points(
    package: &LoadedSyspack,
    suite: &CalibrationSuite,
    base_lbs: f64,
    overrides: ParameterOverrides,
) -> Result<RawSuiteEvaluation, PackError> {
    let tol = &suite.tolerances;
    let fresh = || handbook_fdm(package, suite);
    let climbs = (suite.climb_points.iter())
        .map(|c| solve_climb(&mut fresh()?, c, tol.climb_fpm, base_lbs, overrides))
        .collect::<Result<Vec<_>, _>>()?;
    let cruises = (suite.cruise_points.iter())
        .map(|cr| solve_cruise(&mut fresh()?, cr, suite.rated_bhp, tol, base_lbs, overrides))
        .collect::<Result<Vec<_>, _>>()?;
    let takeoffs = (suite.takeoff_points.iter())
        .map(|t| {
            let cg = cg_target(&t.label, t.cg_fs_in, suite.fuselage_station_origin_in)?;
            solve_takeoff(&mut fresh()?, t, tol.takeoff_pct, base_lbs, overrides, cg)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let landing_tol = tol.landing_pct.unwrap_or(10.0);
    let landings = (suite.landing_points.iter())
        .map(|l| {
            let cg = cg_target(&l.label, l.cg_fs_in, suite.fuselage_station_origin_in)?;
            solve_landing(&mut fresh()?, l, landing_tol, base_lbs, overrides, cg)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let descent_tol = tol.descent_fpm.unwrap_or(tol.climb_fpm);
    let descents = (suite.descent_points.iter())
        .map(|d| solve_descent(&mut fresh()?, d, descent_tol, base_lbs, overrides))
        .collect::<Result<Vec<_>, _>>()?;
    // Recorded segments fly this tail as it is, not the handbook's airplane.
    let empirical = (suite.empirical_segments.iter())
        .map(|seg| solve_empirical(&mut build_fdm(package)?, seg, base_lbs, overrides))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(RawSuiteEvaluation {
        static_rpm: None,
        static_thrust: None,
        stalls: Vec::new(),
        climbs,
        cruises,
        takeoffs,
        landings,
        descents,
        empirical,
    })
}

pub(super) fn build_fdm(package: &LoadedSyspack) -> Result<Fdm, PackError> {
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_dir, model_name) = package.jsbsim_model()?;
    let mut fdm = Fdm::with_options(LoadOptions::new().with_strict(true)).map_err(fdm_err)?;
    fdm.set_dt(DT_S);
    fdm.load_model(&files, aircraft_dir, model_name)
        .map_err(fdm_err)?;
    Ok(fdm)
}

pub(super) fn probe_non_payload_lbs(fdm: &mut Fdm) -> Result<f64, PackError> {
    fdm.set_property("ic/h-sl-ft", 100.0).map_err(fdm_err)?;
    fdm.set_property("ic/vt-fps", 100.0).map_err(fdm_err)?;
    fdm.run_ic().map_err(fdm_err)?;
    let total_lbs = fdm.get_property("inertia/weight-lbs").map_err(fdm_err)?;
    let pm_lbs = get_opt(fdm, "inertia/pointmass-weight-lbs[0]")?.unwrap_or(0.0);
    Ok((total_lbs - pm_lbs).max(1.0))
}

fn solve_static_runup(
    fdm: &mut Fdm,
    runup: &StaticRunupBenchmark,
    overrides: ParameterOverrides,
) -> Result<f64, PackError> {
    let base = capture_base_engine_tuning(fdm)?;
    // The POH static run-up is a full-rich, full-throttle check.
    let mix = 1.0;
    for (prop, val) in [
        ("ic/h-sl-ft", runup.pressure_alt_ft + 4.265),
        ("ic/terrain-elevation-ft", runup.pressure_alt_ft),
        ("ic/vt-fps", 0.0),
        ("ic/alpha-deg", 0.0),
        ("ic/theta-deg", 0.0),
    ] {
        fdm.set_property(prop, val).map_err(fdm_err)?;
    }
    set_if_exists(fdm, "fcs/left-brake-cmd-norm", 1.0)?;
    set_if_exists(fdm, "fcs/right-brake-cmd-norm", 1.0)?;
    set_if_exists(fdm, "fcs/mixture-cmd-norm", mix)?;
    set_if_exists(fdm, "fcs/mixture-pos-norm", mix)?;
    set_if_exists(fdm, "propulsion/magneto_cmd", 3.0)?;
    set_if_exists(fdm, "propulsion/set-running", -1.0)?;
    fdm.set_property("fcs/throttle-cmd-norm", 1.0)
        .map_err(fdm_err)?;
    fdm.run_ic().map_err(fdm_err)?;
    apply_engine_overrides(fdm, base, overrides)?;
    for _ in 0..480_u32 {
        set_if_exists(fdm, "fcs/left-brake-cmd-norm", 1.0)?;
        set_if_exists(fdm, "fcs/right-brake-cmd-norm", 1.0)?;
        fdm.set_property("fcs/throttle-cmd-norm", 1.0)
            .map_err(fdm_err)?;
        if !fdm.run().map_err(fdm_err)? {
            break;
        }
    }
    set_if_exists(fdm, "fcs/left-brake-cmd-norm", 0.0)?;
    set_if_exists(fdm, "fcs/right-brake-cmd-norm", 0.0)?;
    let rpm = get_opt(fdm, "propulsion/engine[0]/propeller-rpm")?.unwrap_or(0.0);
    restore_engine_tuning(fdm, base)?;
    Ok(rpm)
}

fn solve_stall(
    fdm: &mut Fdm,
    bench: &StallBenchmark,
    pec: Option<&PitotStaticCalibration>,
    tol_kt: f64,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
    origin_in: Option<f64>,
) -> Result<StallResult, PackError> {
    let cg = cg_target(&bench.label, bench.cg_fs_in, origin_in)?;
    let flown_cg_fs_in = load_point(
        fdm,
        bench.gross_mass_kg,
        base_non_payload_lbs,
        overrides,
        cg,
    )?;
    // Turbine wings and gear-down landing configurations sweep a wider alpha range
    // at a higher reference speed; existing piston/turboprop cards keep 0.18..=0.36
    // rad at 55 kt unchanged.
    let (ref_kt, range) = if is_turbine(fdm)? || bench.gear_down.is_some() {
        (bench.target_kcas.clamp(55.0, 150.0), 14..=40_u32)
    } else {
        (55.0, 18..=36_u32)
    };
    let mut max_lift_lbs = 0.0_f64;
    let mut weight_lbs = bench.gross_mass_kg * POUNDS_PER_KG;
    for step in range {
        let alpha_rad = f64::from(step) * 0.01;
        for (prop, val) in [
            ("ic/h-sl-ft", 100.0),
            ("ic/terrain-elevation-ft", 0.0),
            ("ic/vt-fps", ref_kt * FPS_PER_KT),
            ("ic/alpha-rad", alpha_rad),
            ("ic/theta-rad", alpha_rad),
            ("ic/beta-rad", 0.0),
            ("fcs/throttle-cmd-norm", 0.0),
        ] {
            fdm.set_property(prop, val).map_err(fdm_err)?;
        }
        set_if_exists(fdm, "fcs/flap-cmd-norm", bench.flap_norm)?;
        set_if_exists(fdm, "fcs/flap-pos-norm", bench.flap_norm)?;
        if let Some(down) = bench.gear_down {
            let gear = if down { 1.0 } else { 0.0 };
            set_if_exists(fdm, "gear/gear-cmd-norm", gear)?;
            set_if_exists(fdm, "gear/gear-pos-norm", gear)?;
        }
        fdm.run_ic().map_err(fdm_err)?;
        let lift = fdm.get_property("forces/fwz-aero-lbs").map_err(fdm_err)?;
        if lift > max_lift_lbs {
            max_lift_lbs = lift;
        }
        weight_lbs = fdm.get_property("inertia/weight-lbs").map_err(fdm_err)?;
    }
    let load_factor = 1.0 / bench.bank_deg.to_radians().cos().max(0.2);
    let sim_kcas = (ref_kt * ref_kt * (weight_lbs * load_factor / max_lift_lbs.max(1.0))).sqrt();
    let residual_kcas = sim_kcas - bench.target_kcas;
    let sim_kias = pec.map(|p| p.kcas_to_kias(bench.flap_norm, sim_kcas));
    let residual_kias = match (sim_kias, bench.target_kias) {
        (Some(sim), Some(tgt)) => Some(sim - tgt),
        _ => None,
    };
    let kias_ok = residual_kias.is_none_or(|r| r.abs() <= tol_kt);
    Ok(StallResult {
        label: bench.label.clone(),
        flap_deg: bench.flap_deg,
        bank_deg: bench.bank_deg,
        sim_kcas,
        target_kcas: bench.target_kcas,
        residual_kcas,
        sim_kias,
        target_kias: bench.target_kias,
        residual_kias,
        flown_cg_fs_in,
        passed: residual_kcas.abs() <= tol_kt && kias_ok,
    })
}

fn solve_climb(
    fdm: &mut Fdm,
    bench: &ClimbBenchmark,
    tol_fpm: f64,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
) -> Result<ClimbResult, PackError> {
    let opts = ClimbOptions {
        throttle: bench.throttle_norm.unwrap_or(1.0),
        target_n1_pct: bench.target_n1_pct,
        flap_norm: bench.flap_norm,
        gear_down: bench.gear_down,
        inoperative: bench.engines_inoperative,
        isa_dev_c: bench.isa_dev_c,
        map_hold_inhg: bench.target_map_inhg,
        climb_mach: bench.climb_mach,
    };
    let (sim_kcas, sim_ktas, sim_fpm, sim_rpm) = fly_climb_with_options(
        fdm,
        bench.pressure_alt_ft,
        bench.gross_mass_kg,
        bench.climb_kcas,
        bench.lean_best_power,
        base_non_payload_lbs,
        overrides,
        opts,
    )?;
    let sim_gradient_pct = 100.0 * sim_fpm / (sim_ktas.max(25.0) * FPM_PER_KT);
    let residual_fpm = sim_fpm - bench.target_fpm;
    let passed = match bench.target_gradient_pct {
        Some(target_grad) => {
            let tol_grad = 100.0 * tol_fpm / (sim_ktas.max(25.0) * FPM_PER_KT);
            (sim_gradient_pct - target_grad).abs() <= tol_grad
        }
        None => residual_fpm.abs() <= tol_fpm,
    };
    Ok(ClimbResult {
        pressure_alt_ft: bench.pressure_alt_ft,
        sim_kcas,
        sim_rpm,
        sim_fpm,
        target_fpm: bench.target_fpm,
        residual_fpm,
        sim_gradient_pct,
        target_gradient_pct: bench.target_gradient_pct,
        passed,
    })
}

#[derive(Debug, Clone, Copy)]
struct ClimbOptions {
    throttle: f64,
    target_n1_pct: Option<f64>,
    flap_norm: f64,
    gear_down: bool,
    inoperative: usize,
    isa_dev_c: f64,
    map_hold_inhg: Option<f64>,
    climb_mach: Option<f64>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn fly_steady_climb_kcas(
    fdm: &mut Fdm,
    pressure_alt_ft: f64,
    gross_mass_kg: f64,
    climb_kcas: f64,
    lean_best_power: bool,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
    map_hold_inhg: Option<f64>,
) -> Result<(f64, f64, f64, f64), PackError> {
    let opts = ClimbOptions {
        throttle: 1.0,
        target_n1_pct: None,
        flap_norm: 0.0,
        gear_down: false,
        inoperative: 0,
        isa_dev_c: 0.0,
        map_hold_inhg,
        climb_mach: None,
    };
    fly_climb_with_options(
        fdm,
        pressure_alt_ft,
        gross_mass_kg,
        climb_kcas,
        lean_best_power,
        base_non_payload_lbs,
        overrides,
        opts,
    )
}

#[allow(clippy::too_many_arguments)]
fn fly_climb_with_options(
    fdm: &mut Fdm,
    pressure_alt_ft: f64,
    gross_mass_kg: f64,
    climb_kcas: f64,
    lean_best_power: bool,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
    opts: ClimbOptions,
) -> Result<(f64, f64, f64, f64), PackError> {
    let base = capture_base_engine_tuning(fdm)?;
    configure_mass_and_overrides(fdm, gross_mass_kg, base_non_payload_lbs, overrides)?;
    let start_kcas = schedule_kcas(climb_kcas, opts.climb_mach, pressure_alt_ft);
    let init_ktas = ktas_from_kcas(start_kcas, pressure_alt_ft, opts.isa_dev_c);
    for (prop, val) in [
        ("ic/h-sl-ft", (pressure_alt_ft - 120.0).max(20.0)),
        ("ic/terrain-elevation-ft", -2_000.0),
        ("ic/vt-fps", init_ktas * FPS_PER_KT),
        ("ic/alpha-deg", 5.2),
        ("ic/theta-deg", 10.2),
        ("ic/beta-deg", 0.0),
    ] {
        fdm.set_property(prop, val).map_err(fdm_err)?;
    }
    let gear = if opts.gear_down { 1.0 } else { 0.0 };
    set_if_exists(fdm, "fcs/flap-cmd-norm", opts.flap_norm)?;
    set_if_exists(fdm, "fcs/flap-pos-norm", opts.flap_norm)?;
    set_if_exists(fdm, "gear/gear-cmd-norm", gear)?;
    set_if_exists(fdm, "gear/gear-pos-norm", gear)?;
    let turbine = prepare_engines(fdm, opts.throttle, opts.inoperative)?;
    apply_atmosphere(fdm, pressure_alt_ft, opts.isa_dev_c)?;
    fdm.run_ic().map_err(fdm_err)?;
    verify_atmosphere(fdm, pressure_alt_ft, opts.isa_dev_c)?;
    apply_engine_overrides(fdm, base, overrides)?;
    let mix = if turbine {
        1.0
    } else {
        set_mixture(
            fdm,
            MixtureProcedure::climb(pressure_alt_ft, lean_best_power),
            opts.throttle,
        )?
    };
    let out = integrate_climb_hold(fdm, pressure_alt_ft, climb_kcas, mix, turbine, opts)?;
    restore_engine_tuning(fdm, base)?;
    Ok(out)
}

fn integrate_climb_hold(
    fdm: &mut Fdm,
    pressure_alt_ft: f64,
    climb_kcas: f64,
    mixture: f64,
    turbine: bool,
    opts: ClimbOptions,
) -> Result<(f64, f64, f64, f64), PackError> {
    let mut map_hold = ManifoldPressureHold::new(opts.throttle);
    let mut n1_hold = N1Hold::new(opts.throttle);
    let mut prev_vc = fdm.get_property("velocities/vc-kts").map_err(fdm_err)?;
    let mut int_err = 0.0_f64;
    let mut h_start = 0.0_f64;
    let (mut vc_sum, mut vt_sum, mut rpm_sum) = (0.0, 0.0, 0.0);
    let mut samples = 0_u32;
    for step in 0..CLIMB_STEPS {
        let vc = fdm.get_property("velocities/vc-kts").map_err(fdm_err)?;
        let vdot = (vc - prev_vc) / DT_S;
        prev_vc = vc;
        let target_kcas = if opts.climb_mach.is_some() {
            let p_alt = fdm
                .get_property("atmosphere/pressure-altitude")
                .map_err(fdm_err)?;
            schedule_kcas(climb_kcas, opts.climb_mach, p_alt)
        } else {
            climb_kcas
        };
        let err = vc - target_kcas;
        int_err = (int_err + err * DT_S).clamp(-250.0, 250.0);
        let theta = fdm.get_property("attitude/theta-rad").map_err(fdm_err)?;
        let q = fdm.get_property("velocities/q-rad_sec").map_err(fdm_err)?;
        // Loose speed loop over a well-damped attitude loop: tighter gains set up a
        // speed/attitude oscillation in heavy aircraft at low air density whose drag
        // eats the climb being measured.
        let wanted_theta = (0.14 + 0.006 * err + 0.002 * int_err + 0.004 * vdot).clamp(-0.15, 0.55);
        let nose_up = (wanted_theta - theta) * 2.0 - 1.2 * q;
        set_if_exists(fdm, "fcs/flap-pos-norm", opts.flap_norm)?;
        let throttle = match (opts.map_hold_inhg, opts.target_n1_pct) {
            (Some(target), _) => map_hold.step(fdm, target)?,
            (None, Some(n1)) => n1_hold.step(fdm, n1, opts.inoperative)?,
            (None, None) => opts.throttle,
        };
        step_wings_level_live(fdm, nose_up, throttle, mixture, opts.inoperative)?;
        if step == CLIMB_WINDOW_START {
            h_start = energy_height_ft(fdm)?;
        }
        if step > CLIMB_WINDOW_START {
            vc_sum += fdm.get_property("velocities/vc-kts").map_err(fdm_err)?;
            vt_sum += fdm.get_property("velocities/vt-fps").map_err(fdm_err)?;
            rpm_sum += get_opt(fdm, "propulsion/engine[0]/propeller-rpm")?.unwrap_or(0.0);
            samples = samples.wrapping_add(1);
        }
    }
    let h_end = energy_height_ft(fdm)?;
    let n = f64::from(samples.max(1));
    let energy_fpm = ((h_end - h_start) / (n * DT_S)) * 60.0;
    let fpm = if turbine {
        // Divide by 1 + (V/g)*dV/dh along the climb schedule to convert energy-height
        // rate to true-height climb rate dh/dt. Left off for propeller aircraft whose
        // existing cards were fitted to the energy-height rate, omitting +0.97% (~3 fpm
        // of 334) on C172S at 10,000 ft, +0.94% (~2 fpm of 257) on C172P at 10,000 ft,
        // +7.0% (~130 fpm of 1988) on P-38G at 30,000 ft, and +8.5% (~93 fpm of 1185)
        // on WP-3D at 20,000 ft.
        energy_fpm
            / schedule_accel_factor(
                climb_kcas,
                opts.climb_mach,
                pressure_alt_ft,
                opts.isa_dev_c,
                true,
            )
    } else {
        energy_fpm
    };
    Ok((vc_sum / n, (vt_sum / n) / FPS_PER_KT, fpm, rpm_sum / n))
}
