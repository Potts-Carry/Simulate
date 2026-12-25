//! Turbine engine detection, initialization, per-engine shutdown, PI rating
//! controllers (`N1` and Mach/CAS caps), thrust, and mass-flow fuel helpers.

use jsbsim::Fdm;

use crate::PackError;
use crate::calibration::atmosphere::{apply_atmosphere, verify_atmosphere};
use crate::calibration::cruise::{fdm_err, get_opt, set_if_exists};
use crate::calibration::engines::{engine_count, set_each_engine};
use crate::calibration::jet_results::StaticThrustResult;
use crate::calibration::jet_schema::StaticThrustBenchmark;
use crate::calibration::solver::DT_S;

/// Whether the loaded model represents turbine engines (`n1` present and no
/// piston/turboprop `power-hp` output).
pub(super) fn is_turbine(fdm: &Fdm) -> Result<bool, PackError> {
    let has_n1 = fdm
        .node("propulsion/engine[0]/n1")
        .map_err(fdm_err)?
        .is_some();
    let has_hp = fdm
        .node("propulsion/engine[0]/power-hp")
        .map_err(fdm_err)?
        .is_some();
    Ok(has_n1 && !has_hp)
}

/// Initializes engines running at `throttle`, without touching magnetos or
/// mixture on turbines, and shuts down engines `0..inoperative`.
/// Returns `true` when the model is a turbine.
pub(super) fn prepare_engines(
    fdm: &mut Fdm,
    throttle: f64,
    inoperative: usize,
) -> Result<bool, PackError> {
    let turbine = is_turbine(fdm)?;
    let thr = throttle.clamp(0.0, 1.0);
    set_each_engine(fdm, "fcs/throttle-cmd-norm", thr)?;
    if turbine {
        set_if_exists(fdm, "propulsion/active_engine", -1.0)?;
        set_if_exists(fdm, "propulsion/cutoff_cmd", 0.0)?;
    } else {
        set_each_engine(fdm, "fcs/advance-cmd-norm", 1.0)?;
        set_each_engine(fdm, "fcs/mixture-cmd-norm", 1.0)?;
        set_each_engine(fdm, "fcs/mixture-pos-norm", 1.0)?;
        set_if_exists(fdm, "propulsion/magneto_cmd", 3.0)?;
    }
    set_if_exists(fdm, "propulsion/set-running", -1.0)?;
    for idx in 0..inoperative {
        set_engine_inoperative(fdm, idx, turbine)?;
    }
    Ok(turbine)
}

/// Commands one engine to cutoff/idle without disturbing the remaining engines.
pub(super) fn set_engine_inoperative(
    fdm: &mut Fdm,
    index: usize,
    turbine: bool,
) -> Result<(), PackError> {
    set_if_exists(fdm, &format!("fcs/throttle-cmd-norm[{index}]"), 0.0)?;
    set_if_exists(fdm, &format!("fcs/mixture-cmd-norm[{index}]"), 0.0)?;
    set_if_exists(fdm, &format!("fcs/mixture-pos-norm[{index}]"), 0.0)?;
    set_if_exists(fdm, &format!("propulsion/engine[{index}]/set-running"), 0.0)?;
    if turbine {
        set_if_exists(fdm, "propulsion/active_engine", index as f64)?;
        set_if_exists(fdm, "propulsion/cutoff_cmd", 1.0)?;
    }
    Ok(())
}

/// Sets `throttle` on live engines (`inoperative..count`) and keeps failed
/// engines (`0..inoperative`) at zero throttle.
pub(super) fn set_live_throttle(
    fdm: &mut Fdm,
    throttle: f64,
    inoperative: usize,
) -> Result<(), PackError> {
    let count = engine_count(fdm)?;
    let clamped = throttle.clamp(0.0, 1.0);
    for idx in 0..count {
        let cmd = if idx < inoperative { 0.0 } else { clamped };
        set_if_exists(fdm, &format!("fcs/throttle-cmd-norm[{idx}]"), cmd)?;
    }
    Ok(())
}

/// Nominal avgas density (lb/US gal), used only as a fallback for models
/// that publish volumetric `fuel-flow-rate-gph` without mass-flow
/// `fuel-flow-rate-pps` (turbine/Jet-A engines publish `fuel-flow-rate-pps`).
const AVGAS_LBS_PER_GAL: f64 = 6.0;

/// Total fuel flow across all engines in pounds per hour (`pph`), converting
/// from `fuel-flow-rate-pps` when available (or `fuel-flow-rate-gph` scaled by
/// [`AVGAS_LBS_PER_GAL`] as a fallback when no mass-flow property exists).
pub(super) fn total_fuel_flow_pph(fdm: &mut Fdm) -> Result<Option<f64>, PackError> {
    let has_pps = fdm
        .node("propulsion/engine[0]/fuel-flow-rate-pps")
        .map_err(fdm_err)?
        .is_some();
    let has_gph = fdm
        .node("propulsion/engine[0]/fuel-flow-rate-gph")
        .map_err(fdm_err)?
        .is_some();
    if !has_pps && !has_gph {
        return Ok(None);
    }
    let count = engine_count(fdm)?;
    let mut sum = 0.0_f64;
    for idx in 0..count {
        if has_pps {
            let pps = get_opt(fdm, &format!("propulsion/engine[{idx}]/fuel-flow-rate-pps"))?
                .unwrap_or(0.0);
            sum += pps * 3_600.0;
        } else {
            let gph = get_opt(fdm, &format!("propulsion/engine[{idx}]/fuel-flow-rate-gph"))?
                .unwrap_or(0.0);
            sum += gph * AVGAS_LBS_PER_GAL;
        }
    }
    Ok(Some(sum))
}

/// Sum of net thrust across all engines (`lbf`).
pub(super) fn total_thrust_lbf(fdm: &mut Fdm) -> Result<f64, PackError> {
    let count = engine_count(fdm)?;
    let mut sum = 0.0_f64;
    for idx in 0..count {
        sum += get_opt(fdm, &format!("propulsion/engine[{idx}]/thrust-lbs"))?.unwrap_or(0.0);
    }
    Ok(sum)
}

/// Mean fan speed (`N1`, %) across live engines (`inoperative..count`).
pub(super) fn mean_live_n1_pct(
    fdm: &mut Fdm,
    inoperative: usize,
) -> Result<Option<f64>, PackError> {
    let count = engine_count(fdm)?;
    if inoperative >= count {
        return Ok(None);
    }
    let first = format!("propulsion/engine[{inoperative}]/n1");
    if fdm.node(&first).map_err(fdm_err)?.is_none() {
        return Ok(None);
    }
    let mut sum = 0.0_f64;
    let mut n = 0_u32;
    for idx in inoperative..count {
        if let Some(val) = get_opt(fdm, &format!("propulsion/engine[{idx}]/n1"))? {
            sum += val;
            n = n.wrapping_add(1);
        }
    }
    if n == 0 {
        Ok(None)
    } else {
        Ok(Some(sum / f64::from(n)))
    }
}

/// PI throttle controller holding mean live-engine `N1` (%) at a target setting.
#[derive(Debug, Clone, Copy)]
pub(super) struct N1Hold {
    integral: f64,
}

impl N1Hold {
    /// Initializes the integrator at `initial_throttle`.
    pub(super) const fn new(initial_throttle: f64) -> Self {
        Self {
            integral: initial_throttle,
        }
    }

    /// Computes the next normalized throttle command to track `target_n1_pct`.
    pub(super) fn step(
        &mut self,
        fdm: &mut Fdm,
        target_n1_pct: f64,
        inoperative: usize,
    ) -> Result<f64, PackError> {
        let Some(n1) = mean_live_n1_pct(fdm, inoperative)? else {
            return Ok(self.integral.clamp(0.0, 1.0));
        };
        let err = target_n1_pct - n1;
        self.integral = (self.integral + 0.015 * err * DT_S).clamp(0.0, 1.0);
        Ok((self.integral + 0.025 * err).clamp(0.0, 1.0))
    }
}

/// PI throttle controller holding an airspeed limit (`target_mach` and/or `max_kcas`).
#[derive(Debug, Clone, Copy)]
pub(super) struct SpeedThrottleHold {
    integral: f64,
}

impl SpeedThrottleHold {
    /// Initializes the integrator at `initial_throttle`.
    pub(super) const fn new(initial_throttle: f64) -> Self {
        Self {
            integral: initial_throttle,
        }
    }

    /// Computes the next normalized throttle command respecting Mach and CAS limits.
    pub(super) fn step(
        &mut self,
        fdm: &mut Fdm,
        target_mach: Option<f64>,
        max_kcas: Option<f64>,
    ) -> Result<f64, PackError> {
        let mach = fdm.get_property("velocities/mach").map_err(fdm_err)?;
        let vc = fdm.get_property("velocities/vc-kts").map_err(fdm_err)?;
        let mut err = f64::INFINITY;
        if let Some(m) = target_mach {
            err = err.min((m - mach) * 400.0);
        }
        if let Some(v) = max_kcas {
            err = err.min(v - vc);
        }
        if !err.is_finite() {
            return Ok(self.integral.clamp(0.0, 1.0));
        }
        self.integral = (self.integral + 0.008 * err * DT_S).clamp(0.0, 1.0);
        Ok((self.integral + 0.025 * err).clamp(0.0, 1.0))
    }
}

/// Runs a static ground thrust check at `bench.pressure_alt_ft` and `bench.isa_dev_c`.
pub(super) fn solve_static_thrust(
    fdm: &mut Fdm,
    bench: &StaticThrustBenchmark,
) -> Result<StaticThrustResult, PackError> {
    let cg_z_in = get_opt(fdm, "inertia/cg-z-in")?.unwrap_or(0.0);
    let mut lowest_in = f64::INFINITY;
    for idx in 0..16_usize {
        match get_opt(fdm, &format!("gear/unit[{idx}]/z-position"))? {
            Some(z) => lowest_in = lowest_in.min(z),
            None => break,
        }
    }
    let rest_ft = if lowest_in.is_finite() {
        (cg_z_in - lowest_in) / 12.0
    } else {
        4.0
    };
    for (prop, val) in [
        ("ic/h-sl-ft", bench.pressure_alt_ft + rest_ft),
        ("ic/terrain-elevation-ft", bench.pressure_alt_ft),
        ("ic/vt-fps", 0.0),
        ("ic/alpha-deg", 0.0),
        ("ic/theta-deg", 0.0),
    ] {
        fdm.set_property(prop, val).map_err(fdm_err)?;
    }
    prepare_engines(fdm, bench.throttle_norm, 0)?;
    set_if_exists(fdm, "fcs/left-brake-cmd-norm", 1.0)?;
    set_if_exists(fdm, "fcs/right-brake-cmd-norm", 1.0)?;
    apply_atmosphere(fdm, bench.pressure_alt_ft, bench.isa_dev_c)?;
    fdm.run_ic().map_err(fdm_err)?;
    verify_atmosphere(fdm, bench.pressure_alt_ft, bench.isa_dev_c)?;
    for _ in 0..600_u32 {
        set_if_exists(fdm, "fcs/left-brake-cmd-norm", 1.0)?;
        set_if_exists(fdm, "fcs/right-brake-cmd-norm", 1.0)?;
        set_live_throttle(fdm, bench.throttle_norm, 0)?;
        if !fdm.run().map_err(fdm_err)? {
            break;
        }
    }
    let count = engine_count(fdm)?;
    let raw_thrust = total_thrust_lbf(fdm)?;
    let sim_thrust_lbf = if bench.per_engine {
        raw_thrust / count as f64
    } else {
        raw_thrust
    };
    let sim_n1_pct = mean_live_n1_pct(fdm, 0)?;
    let thrust_ok =
        sim_thrust_lbf >= bench.min_thrust_lbf && sim_thrust_lbf <= bench.max_thrust_lbf;
    let n1_ok = match sim_n1_pct {
        Some(n1) => {
            bench.min_n1_pct.is_none_or(|lo| n1 >= lo) && bench.max_n1_pct.is_none_or(|hi| n1 <= hi)
        }
        None => bench.min_n1_pct.is_none() && bench.max_n1_pct.is_none(),
    };
    Ok(StaticThrustResult {
        sim_thrust_lbf,
        min_thrust_lbf: bench.min_thrust_lbf,
        max_thrust_lbf: bench.max_thrust_lbf,
        sim_n1_pct,
        passed: thrust_ok && n1_ok,
    })
}
