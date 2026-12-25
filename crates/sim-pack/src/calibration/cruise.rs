//! Closed-loop 6-DoF JSBSim level-cruise, empirical-segment, and shared FDM
//! flight-control primitives.

use jsbsim::Fdm;

use crate::PackError;
use crate::calibration::atmosphere::{apply_atmosphere, verify_atmosphere};
use crate::calibration::engines::{
    GovernorHold, ManifoldPressureHold, engine_count, has_governor, set_each_engine,
};
use crate::calibration::mixture::{MixtureProcedure, set_mixture};
use crate::calibration::results::CruiseResult;
use crate::calibration::schema::{CalibrationTolerances, CruiseBenchmark};
use crate::calibration::solver::{DT_S, FPS_PER_KT, ParameterOverrides};
use crate::calibration::turbine::{
    N1Hold, SpeedThrottleHold, mean_live_n1_pct, prepare_engines, total_fuel_flow_pph,
};

pub(super) fn solve_cruise(
    fdm: &mut Fdm,
    bench: &CruiseBenchmark,
    rated_bhp: Option<f64>,
    tol: &CalibrationTolerances,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
) -> Result<CruiseResult, PackError> {
    let opts = CruiseOptions {
        target_mach: bench.target_mach,
        max_kcas: bench.max_kcas,
        target_n1_pct: bench.target_n1_pct,
        isa_dev_c: bench.isa_dev_c,
    };
    let LevelPoint {
        ktas: sim_ktas,
        rpm: sim_rpm,
        mach: sim_mach,
        n1_pct: sim_n1_pct,
        pph: sim_pph,
        engine0_hp: sim_hp,
        engine0_gph: sim_gph,
        ..
    } = fly_level_cruise_with_options(
        fdm,
        bench.pressure_alt_ft,
        bench.gross_mass_kg,
        bench.target_rpm,
        bench.fixed_throttle,
        bench.target_ktas,
        base_non_payload_lbs,
        overrides,
        bench.target_map_inhg,
        opts,
    )?;
    let residual_ktas = sim_ktas - bench.target_ktas;
    let sim_pct_bhp = match (sim_hp, rated_bhp) {
        (Some(hp), Some(max_hp)) if max_hp > 0.0 => Some(100.0 * hp / max_hp),
        _ => None,
    };
    let residual_gph = match (sim_gph, bench.target_gph) {
        (Some(s), Some(t)) => Some(s - t),
        _ => None,
    };
    let residual_pph = match (sim_pph, bench.target_pph) {
        (Some(s), Some(t)) => Some(s - t),
        _ => None,
    };
    let bhp_ok = match (sim_pct_bhp, bench.target_pct_bhp) {
        (Some(s), Some(t)) => (s - t).abs() <= tol.cruise_pct_bhp,
        _ => true,
    };
    let gph_ok = residual_gph.is_none_or(|r| r.abs() <= tol.cruise_gph);
    let pph_ok = residual_pph.is_none_or(|r| r.abs() <= tol.cruise_pph.unwrap_or(100.0));
    Ok(CruiseResult {
        pressure_alt_ft: bench.pressure_alt_ft,
        commanded_rpm: bench.target_rpm.unwrap_or(0.0),
        sim_rpm,
        sim_ktas,
        target_ktas: bench.target_ktas,
        residual_ktas,
        sim_pct_bhp,
        target_pct_bhp: bench.target_pct_bhp,
        sim_gph,
        target_gph: bench.target_gph,
        residual_gph,
        sim_mach,
        sim_n1_pct,
        sim_pph,
        target_pph: bench.target_pph,
        residual_pph,
        passed: residual_ktas.abs() <= tol.cruise_ktas && gph_ok && pph_ok && bhp_ok,
    })
}

pub(super) use crate::calibration::empirical::{
    BaseEngineTuning, apply_engine_overrides, capture_base_engine_tuning,
    configure_mass_and_overrides, restore_engine_tuning,
};

#[derive(Debug, Clone, Copy, Default)]
struct CruiseOptions {
    target_mach: Option<f64>,
    max_kcas: Option<f64>,
    target_n1_pct: Option<f64>,
    isa_dev_c: f64,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn fly_level_cruise(
    fdm: &mut Fdm,
    pressure_alt_ft: f64,
    gross_mass_kg: f64,
    target_rpm: Option<f64>,
    fixed_throttle: Option<f64>,
    seed_ktas: f64,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
    map_hold_inhg: Option<f64>,
) -> Result<LevelPoint, PackError> {
    fly_level_cruise_with_options(
        fdm,
        pressure_alt_ft,
        gross_mass_kg,
        target_rpm,
        fixed_throttle,
        seed_ktas,
        base_non_payload_lbs,
        overrides,
        map_hold_inhg,
        CruiseOptions::default(),
    )
}

#[allow(clippy::too_many_arguments)]
fn fly_level_cruise_with_options(
    fdm: &mut Fdm,
    pressure_alt_ft: f64,
    gross_mass_kg: f64,
    target_rpm: Option<f64>,
    fixed_throttle: Option<f64>,
    seed_ktas: f64,
    base_non_payload_lbs: f64,
    overrides: ParameterOverrides,
    map_hold_inhg: Option<f64>,
    opts: CruiseOptions,
) -> Result<LevelPoint, PackError> {
    let base = capture_base_engine_tuning(fdm)?;
    configure_mass_and_overrides(fdm, gross_mass_kg, base_non_payload_lbs, overrides)?;
    let init_thr = fixed_throttle.unwrap_or(0.78).clamp(0.05, 1.0);
    for (prop, val) in [
        ("ic/h-sl-ft", pressure_alt_ft),
        ("ic/terrain-elevation-ft", -1_000.0),
        ("ic/vt-fps", seed_ktas * FPS_PER_KT),
        ("ic/alpha-deg", 1.8),
        ("ic/theta-deg", 1.8),
        ("ic/beta-deg", 0.0),
    ] {
        fdm.set_property(prop, val).map_err(fdm_err)?;
    }
    set_if_exists(fdm, "fcs/flap-cmd-norm", 0.0)?;
    set_if_exists(fdm, "fcs/flap-pos-norm", 0.0)?;
    set_if_exists(fdm, "gear/gear-cmd-norm", 0.0)?;
    set_if_exists(fdm, "gear/gear-pos-norm", 0.0)?;
    let turbine = prepare_engines(fdm, init_thr, 0)?;
    apply_atmosphere(fdm, pressure_alt_ft, opts.isa_dev_c)?;
    fdm.run_ic().map_err(fdm_err)?;
    verify_atmosphere(fdm, pressure_alt_ft, opts.isa_dev_c)?;
    apply_engine_overrides(fdm, base, overrides)?;
    // POH cruise tables assume the recommended lean mixture, 50°F rich of peak EGT.
    let mix = if turbine {
        1.0
    } else {
        set_mixture(fdm, MixtureProcedure::RichOfPeakEgt(50.0), init_thr)?
    };
    let power = CruisePower {
        target_rpm,
        fixed_throttle,
        map_hold_inhg,
        target_n1_pct: opts.target_n1_pct,
        target_mach: opts.target_mach,
        max_kcas: opts.max_kcas,
        governed: !turbine && has_governor(fdm)?,
        turbine,
    };
    let out = integrate_cruise_hold(fdm, pressure_alt_ft, power, mix)?;
    restore_engine_tuning(fdm, base)?;
    Ok(out)
}

/// How a cruise point sets power: a fixed-pitch propeller reaches `target_rpm` with
/// the throttle; a governed one holds it with the propeller lever while the throttle
/// holds `map_hold_inhg` (or stays at `fixed_throttle`). A turbine holds `target_n1_pct`
/// (or `fixed_throttle`) and honors optional `target_mach` / `max_kcas` speed caps.
#[derive(Debug, Clone, Copy)]
struct CruisePower {
    target_rpm: Option<f64>,
    fixed_throttle: Option<f64>,
    map_hold_inhg: Option<f64>,
    target_n1_pct: Option<f64>,
    target_mach: Option<f64>,
    max_kcas: Option<f64>,
    governed: bool,
    turbine: bool,
}

/// One settled level point: the means of its last 6 s block.
#[derive(Debug, Clone, Copy)]
pub(super) struct LevelPoint {
    /// True airspeed (`KTAS`).
    pub ktas: f64,
    /// Engine 0 propeller RPM.
    pub rpm: f64,
    /// Settled Mach number.
    pub mach: f64,
    /// Mean live-engine fan speed (`N1`, %), when published.
    pub n1_pct: Option<f64>,
    /// Total fuel flow across all engines (`lb/hr`), when published.
    pub pph: Option<f64>,
    /// Engine 0 brake power (`hp`), when the model publishes it. Handbook
    /// cruise tables quote one engine, so calibration compares this.
    pub engine0_hp: Option<f64>,
    /// Engine 0 fuel flow (`US gal/hr`), when the model publishes it.
    pub engine0_gph: Option<f64>,
    /// Brake power summed over every engine (`hp`).
    pub total_hp: Option<f64>,
    /// Fuel flow summed over every engine (`US gal/hr`).
    pub total_gph: Option<f64>,
    /// Propeller or engine thrust summed over every engine (`lbf`).
    pub total_thrust_lbf: f64,
}

/// Frames in one averaging block (6 s).
const CRUISE_BLOCK_STEPS: u32 = 720;
/// Blocks flown before convergence is tested (30 s).
const CRUISE_MIN_BLOCKS: u32 = 5;
/// Longest a level point flies before its last block is taken as it stands (600 s).
const CRUISE_MAX_BLOCKS: u32 = 100;
/// Change in block-mean speed (kt) below which the speed has settled.
const CRUISE_SETTLED_KT: f64 = 0.05;

/// Flies level at the power `power` sets until the true airspeed settles, and
/// returns the means of its last 6 s block.
/// A fixed flight time would leave a heavy aircraft still accelerating, so the
/// result would depend on the speed it started from.
fn integrate_cruise_hold(
    fdm: &mut Fdm,
    pressure_alt_ft: f64,
    power: CruisePower,
    mixture: f64,
) -> Result<LevelPoint, PackError> {
    let has_hp = fdm
        .node("propulsion/engine[0]/power-hp")
        .map_err(fdm_err)?
        .is_some();
    let has_gph = fdm
        .node("propulsion/engine[0]/fuel-flow-rate-gph")
        .map_err(fdm_err)?
        .is_some();
    let has_n1 = mean_live_n1_pct(fdm, 0)?.is_some();
    let has_pph = total_fuel_flow_pph(fdm)?.is_some();
    let engines = engine_count(fdm)?;
    let mut control = CruiseControl::new(power);
    let mut previous_kt = f64::NAN;
    let mut block = [0.0_f64; 10];
    for block_index in 0..CRUISE_MAX_BLOCKS {
        block = [0.0; 10];
        for _ in 0..CRUISE_BLOCK_STEPS {
            let rpm = control.step(fdm, pressure_alt_ft, mixture)?;
            let [hp, gph, thrust] = engine_totals(fdm, engines)?;
            let sample = [
                fdm.get_property("velocities/vt-fps").map_err(fdm_err)?,
                rpm,
                get_opt(fdm, "propulsion/engine[0]/power-hp")?.unwrap_or(0.0),
                get_opt(fdm, "propulsion/engine[0]/fuel-flow-rate-gph")?.unwrap_or(0.0),
                hp,
                gph,
                thrust,
                fdm.get_property("velocities/mach").map_err(fdm_err)?,
                mean_live_n1_pct(fdm, 0)?.unwrap_or(0.0),
                total_fuel_flow_pph(fdm)?.unwrap_or(0.0),
            ];
            for (sum, value) in block.iter_mut().zip(sample) {
                *sum += value;
            }
        }
        let n = f64::from(CRUISE_BLOCK_STEPS);
        block = block.map(|sum| sum / n);
        let kt = block[0] / FPS_PER_KT;
        if block_index + 1 >= CRUISE_MIN_BLOCKS && (kt - previous_kt).abs() < CRUISE_SETTLED_KT {
            break;
        }
        previous_kt = kt;
    }
    let [
        vt_fps,
        rpm,
        hp,
        gph,
        total_hp,
        total_gph,
        total_thrust_lbf,
        mach,
        n1,
        pph,
    ] = block;
    Ok(LevelPoint {
        ktas: vt_fps / FPS_PER_KT,
        rpm,
        mach,
        n1_pct: has_n1.then_some(n1),
        pph: has_pph.then_some(pph),
        engine0_hp: has_hp.then_some(hp),
        engine0_gph: has_gph.then_some(gph),
        total_hp: has_hp.then_some(total_hp),
        total_gph: has_gph.then_some(total_gph),
        total_thrust_lbf,
    })
}

/// `[brake hp, fuel US gal/hr, thrust lbf]` summed over `engines` engines.
fn engine_totals(fdm: &mut Fdm, engines: usize) -> Result<[f64; 3], PackError> {
    let mut totals = [0.0_f64; 3];
    for n in 0..engines {
        for (total, name) in totals
            .iter_mut()
            .zip(["power-hp", "fuel-flow-rate-gph", "thrust-lbs"])
        {
            *total += get_opt(fdm, &format!("propulsion/engine[{n}]/{name}"))?.unwrap_or(0.0);
        }
    }
    Ok(totals)
}

/// The pilot of a level point: pitch holds altitude, the propeller lever holds
/// RPM on a governed propeller, and the throttle holds manifold pressure or RPM.
struct CruiseControl {
    power: CruisePower,
    map_hold: ManifoldPressureHold,
    governor: GovernorHold,
    n1_hold: N1Hold,
    speed_hold: SpeedThrottleHold,
    thr_int: f64,
}

impl CruiseControl {
    fn new(power: CruisePower) -> Self {
        let init = power.fixed_throttle.unwrap_or(0.75);
        Self {
            power,
            map_hold: ManifoldPressureHold::new(init),
            governor: GovernorHold::new(),
            n1_hold: N1Hold::new(init),
            speed_hold: SpeedThrottleHold::new(init),
            thr_int: init,
        }
    }

    /// Flies one frame and returns the propeller RPM it started from.
    fn step(
        &mut self,
        fdm: &mut Fdm,
        pressure_alt_ft: f64,
        mixture: f64,
    ) -> Result<f64, PackError> {
        let CruisePower {
            target_rpm,
            fixed_throttle,
            map_hold_inhg,
            target_n1_pct,
            target_mach,
            max_kcas,
            governed,
            ..
        } = self.power;
        let h_ft = fdm.get_property("position/h-sl-ft").map_err(fdm_err)?;
        let h_dot = fdm.get_property("velocities/h-dot-fps").map_err(fdm_err)?;
        let theta = fdm.get_property("attitude/theta-rad").map_err(fdm_err)?;
        let q = fdm.get_property("velocities/q-rad_sec").map_err(fdm_err)?;
        let wanted_theta = ((pressure_alt_ft - h_ft) * 0.0025 - h_dot * 0.018).clamp(-0.12, 0.22);
        let nose_up = (wanted_theta - theta) * 2.6 - 0.55 * q;
        let rpm = get_opt(fdm, "propulsion/engine[0]/propeller-rpm")?.unwrap_or(0.0);
        if governed {
            let lever = match target_rpm {
                Some(tgt) => self.governor.step(fdm, tgt)?,
                None => 1.0,
            };
            set_each_engine(fdm, "fcs/advance-cmd-norm", lever)?;
        }
        let mut thr = match (map_hold_inhg, target_n1_pct, target_rpm) {
            (Some(map), _, _) => self.map_hold.step(fdm, map)?,
            (None, Some(n1), _) => self.n1_hold.step(fdm, n1, 0)?,
            (None, None, Some(tgt)) if !governed => {
                let err = tgt - rpm;
                self.thr_int = (self.thr_int + 0.0014 * err * DT_S).clamp(0.05, 1.0);
                (self.thr_int + 0.0018 * err).clamp(0.05, 1.0)
            }
            _ => fallback_throttle(&self.power),
        };
        if target_mach.is_some() || max_kcas.is_some() {
            let cap = self.speed_hold.step(fdm, target_mach, max_kcas)?;
            thr = if fixed_throttle.is_none() && target_n1_pct.is_none() && map_hold_inhg.is_none()
            {
                cap
            } else {
                thr.min(cap)
            };
        }
        step_wings_level(fdm, nose_up, thr, mixture)?;
        Ok(rpm)
    }
}

fn fallback_throttle(power: &CruisePower) -> f64 {
    let default_thr = if power.turbine { 1.0 } else { 0.75 };
    power.fixed_throttle.unwrap_or(default_thr).clamp(0.0, 1.0)
}

pub(super) fn step_wings_level(
    fdm: &mut Fdm,
    nose_up_cmd: f64,
    throttle: f64,
    mixture: f64,
) -> Result<(), PackError> {
    step_wings_level_live(fdm, nose_up_cmd, throttle, mixture, 0)
}

pub(super) fn step_wings_level_live(
    fdm: &mut Fdm,
    nose_up_cmd: f64,
    throttle: f64,
    mixture: f64,
    inoperative: usize,
) -> Result<(), PackError> {
    let phi = fdm.get_property("attitude/phi-rad").map_err(fdm_err)?;
    let p = fdm.get_property("velocities/p-rad_sec").map_err(fdm_err)?;
    let beta = fdm.get_property("aero/beta-rad").map_err(fdm_err)?;
    let r = fdm.get_property("velocities/r-rad_sec").map_err(fdm_err)?;
    fdm.set_property("fcs/elevator-cmd-norm", (-nose_up_cmd).clamp(-1.0, 1.0))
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
    if inoperative == 0 {
        set_each_engine(fdm, "fcs/throttle-cmd-norm", throttle)?;
    } else {
        crate::calibration::turbine::set_live_throttle(fdm, throttle, inoperative)?;
    }
    set_each_engine(fdm, "fcs/mixture-cmd-norm", mixture)?;
    set_each_engine(fdm, "fcs/mixture-pos-norm", mixture)?;
    let _keep_running = fdm.run().map_err(fdm_err)?;
    Ok(())
}

pub(super) fn set_if_exists(fdm: &mut Fdm, prop: &str, val: f64) -> Result<(), PackError> {
    if fdm.node(prop).map_err(fdm_err)?.is_some() {
        fdm.set_property(prop, val).map_err(fdm_err)?;
    }
    Ok(())
}

pub(super) fn get_opt(fdm: &mut Fdm, prop: &str) -> Result<Option<f64>, PackError> {
    if fdm.node(prop).map_err(fdm_err)?.is_some() {
        Ok(Some(fdm.get_property(prop).map_err(fdm_err)?))
    } else {
        Ok(None)
    }
}

pub(super) fn fdm_err(err: jsbsim::Error) -> PackError {
    PackError::CalibrationRun {
        detail: err.to_string(),
    }
}

#[cfg(test)]
mod tests;
