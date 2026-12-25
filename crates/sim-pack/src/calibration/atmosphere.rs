//! International Standard Atmosphere (USSA-1976 troposphere and lower
//! stratosphere) and compressible subsonic airspeed conversions shared by
//! every flight-test solver.

use jsbsim::Fdm;

use crate::PackError;
use crate::calibration::cruise::fdm_err;

/// Feet per meter (exact international definition).
const FT_PER_M: f64 = 1.0 / 0.3048;
/// Earth radius used by USSA-1976 geopotential altitude (ft).
const EARTH_RADIUS_FT: f64 = 6_356_766.0 * FT_PER_M;
/// Standard sea-level temperature (°R, 288.15 K).
const T0_R: f64 = 518.67;
/// Standard sea-level pressure (psf).
const P0_PSF: f64 = 2_116.228;
/// Standard gravity for USSA-1976 hydrostatic balance (ft/s²).
const G0: f64 = 9.806_65 * FT_PER_M;
/// Ratio of specific heats for dry air.
const GAMMA: f64 = 1.4;
/// Specific gas constant for dry air (ft·lbf / (slug·°R)).
const R_AIR: f64 = (8.314_32 / 0.028_964_5) * FT_PER_M * FT_PER_M / 1.8;
/// Standard sea-level speed of sound (ft/s).
const A0_FPS: f64 = 1_116.450_6;
/// Standard sea-level speed of sound (kt).
const A0_KT: f64 = A0_FPS / 1.687_809_857_1;
/// Tropopause geopotential altitude (ft).
const TROPOPAUSE_GEOPOT_FT: f64 = 36_089.238_8;
/// Stratosphere lower isothermal temperature (°R, 216.65 K).
const TROP_TEMP_R: f64 = 389.97;
/// Top of the lower isothermal stratosphere (geopotential ft).
const STRAT_TOP_GEOPOT_FT: f64 = 65_616.797_9;
/// Troposphere temperature lapse rate (°R/geopotential ft, negative).
const LAPSE_R_PER_FT: f64 = (TROP_TEMP_R - T0_R) / TROPOPAUSE_GEOPOT_FT;
/// Specific-heat ratio factor $(\gamma - 1) / 2$ for dry air.
const HALF_GAMMA_M1: f64 = 0.2;
/// Isentropic pressure-temperature exponent $\gamma / (\gamma - 1)$.
const GAMMA_OVER_GM1: f64 = 3.5;
/// Minimum temperature allowed in shifted atmosphere calculations (1 K in °R).
const MIN_TEMP_R: f64 = 1.8;

fn geopotential_ft(alt_ft: f64) -> f64 {
    (alt_ft * EARTH_RADIUS_FT) / (EARTH_RADIUS_FT + alt_ft)
}

/// Ambient temperature (°R) at geometric altitude `alt_ft` with ISA deviation `isa_dev_c` (°C).
pub(super) fn isa_temperature_r(alt_ft: f64, isa_dev_c: f64) -> f64 {
    let h = geopotential_ft(alt_ft).clamp(-2_000.0, STRAT_TOP_GEOPOT_FT);
    let base_r = if h <= TROPOPAUSE_GEOPOT_FT {
        T0_R + LAPSE_R_PER_FT * h
    } else {
        TROP_TEMP_R
    };
    (base_r + 1.8 * isa_dev_c).max(MIN_TEMP_R)
}

/// Static pressure (psf) of the USSA-1976 profile uniformly shifted by `isa_dev_c` (°C)
/// with standard sea-level pressure `P0_PSF`.
pub(super) fn biased_pressure_psf(alt_ft: f64, isa_dev_c: f64) -> f64 {
    let h = geopotential_ft(alt_ft).clamp(-2_000.0, STRAT_TOP_GEOPOT_FT);
    let delta_t_r = 1.8 * isa_dev_c;
    let t0 = (T0_R + delta_t_r).max(MIN_TEMP_R);
    let exp = G0 / (R_AIR * LAPSE_R_PER_FT);
    if h <= TROPOPAUSE_GEOPOT_FT {
        let t_h = (t0 + LAPSE_R_PER_FT * h).max(MIN_TEMP_R);
        P0_PSF * (t0 / t_h).powf(exp)
    } else {
        let t_trop = (TROP_TEMP_R + delta_t_r).max(MIN_TEMP_R);
        let p_trop = P0_PSF * (t0 / t_trop).powf(exp);
        p_trop * (-G0 * (h - TROPOPAUSE_GEOPOT_FT) / (R_AIR * t_trop)).exp()
    }
}

/// Standard-day static pressure (psf) at pressure altitude `alt_ft`.
pub(super) fn isa_pressure_psf(alt_ft: f64) -> f64 {
    biased_pressure_psf(alt_ft, 0.0)
}

/// Speed of sound (kt) at pressure altitude `alt_ft` and `isa_dev_c` (°C).
pub(super) fn sound_speed_kt(alt_ft: f64, isa_dev_c: f64) -> f64 {
    (GAMMA * R_AIR * isa_temperature_r(alt_ft, isa_dev_c)).sqrt() / 1.687_809_857_1
}

fn mach_from_kcas_at_p(kcas: f64, p_psf: f64) -> f64 {
    let ratio = kcas.max(0.0) / A0_KT;
    let qc = P0_PSF * ((1.0 + HALF_GAMMA_M1 * ratio * ratio).powf(GAMMA_OVER_GM1) - 1.0);
    (5.0 * ((qc / p_psf + 1.0).powf(1.0 / GAMMA_OVER_GM1) - 1.0))
        .max(0.0)
        .sqrt()
}

fn kcas_from_mach_at_p(mach: f64, p_psf: f64) -> f64 {
    let m = mach.max(0.0);
    let qc = p_psf * ((1.0 + HALF_GAMMA_M1 * m * m).powf(GAMMA_OVER_GM1) - 1.0);
    A0_KT
        * (5.0 * ((qc / P0_PSF + 1.0).powf(1.0 / GAMMA_OVER_GM1) - 1.0))
            .max(0.0)
            .sqrt()
}

/// Mach number corresponding to calibrated airspeed `kcas` at pressure altitude `alt_ft`.
pub(super) fn mach_from_kcas(kcas: f64, alt_ft: f64) -> f64 {
    mach_from_kcas_at_p(kcas, isa_pressure_psf(alt_ft))
}

/// Calibrated airspeed (KCAS) corresponding to `mach` at pressure altitude `alt_ft`.
pub(super) fn kcas_from_mach(mach: f64, alt_ft: f64) -> f64 {
    kcas_from_mach_at_p(mach, isa_pressure_psf(alt_ft))
}

/// True airspeed (KTAS) corresponding to `kcas` at pressure altitude `alt_ft` and `isa_dev_c`.
pub(super) fn ktas_from_kcas(kcas: f64, alt_ft: f64, isa_dev_c: f64) -> f64 {
    mach_from_kcas(kcas, alt_ft) * sound_speed_kt(alt_ft, isa_dev_c)
}

/// Effective target calibrated airspeed (KCAS) honoring an optional Mach crossover cap.
pub(super) fn schedule_kcas(kcas: f64, mach_cap: Option<f64>, alt_ft: f64) -> f64 {
    match mach_cap {
        Some(m) if m.is_finite() && m > 0.0 => kcas.min(kcas_from_mach(m, alt_ft)),
        _ => kcas,
    }
}

/// Energy height `h + V^2 / (2g)` (ft) using true geometric height `position/h-sl-ft`
/// and true airspeed `velocities/vt-fps`.
pub(super) fn energy_height_ft(fdm: &mut Fdm) -> Result<f64, PackError> {
    let h = fdm.get_property("position/h-sl-ft").map_err(fdm_err)?;
    let v = fdm.get_property("velocities/vt-fps").map_err(fdm_err)?;
    Ok(h + v * v / (2.0 * G0))
}

/// Acceleration factor `1 + (V / g) * dV/dh` converting steady energy-height rate
/// `d(h + V^2 / 2g)/dt` to geometric (true-height) climb or sink rate `dh/dt` along
/// the `(kcas, mach_cap)` schedule on the day flown (`isa_dev_c`).
///
/// Uses the `delta-T` + `P-sl-psf` calibrated pressure column so `dV/dh` is taken
/// with respect to **true geometric height** `h` (temperature cancels cleanly on
/// non-standard days). Uses a central difference over `+-50 ft` when both endpoints
/// stay on the same side of the CAS/Mach crossover and the tropopause; when straddling
/// either corner, uses a one-sided difference on the side the aircraft is moving into
/// (`climbing == true`: upper/Mach/stratosphere side; `climbing == false`: lower/CAS/
/// troposphere side).
pub(super) fn schedule_accel_factor(
    kcas: f64,
    mach_cap: Option<f64>,
    graded_alt_ft: f64,
    isa_dev_c: f64,
    climbing: bool,
) -> f64 {
    const DH_FT: f64 = 50.0;
    let p_scale = isa_pressure_psf(graded_alt_ft) / biased_pressure_psf(graded_alt_ft, isa_dev_c);
    let sample = |alt_ft: f64| -> (f64, bool) {
        let p_psf = biased_pressure_psf(alt_ft, isa_dev_c) * p_scale;
        let (eff_kcas, mach_limited) = match mach_cap {
            Some(m) if m.is_finite() && m > 0.0 => {
                let m_kcas = kcas_from_mach_at_p(m, p_psf);
                if m_kcas < kcas {
                    (m_kcas, true)
                } else {
                    (kcas, false)
                }
            }
            _ => (kcas, false),
        };
        let a_fps = (GAMMA * R_AIR * isa_temperature_r(alt_ft, isa_dev_c)).sqrt();
        (mach_from_kcas_at_p(eff_kcas, p_psf) * a_fps, mach_limited)
    };
    let h_lo = graded_alt_ft - DH_FT;
    let h_hi = graded_alt_ft + DH_FT;
    let (v_lo, m_lo) = sample(h_lo);
    let (v_mid, _) = sample(graded_alt_ft);
    let (v_hi, m_hi) = sample(h_hi);
    let crosses_trop = geopotential_ft(h_lo) <= TROPOPAUSE_GEOPOT_FT
        && geopotential_ft(h_hi) > TROPOPAUSE_GEOPOT_FT;
    let dv_dh = if m_lo == m_hi && !crosses_trop {
        (v_hi - v_lo) / (2.0 * DH_FT)
    } else if climbing {
        (v_hi - v_mid) / DH_FT
    } else {
        (v_mid - v_lo) / DH_FT
    };
    (1.0 + (v_mid / G0) * dv_dh).max(0.2)
}

/// Sea-level pressure (psf) that makes the shifted `delta-T` column match standard
/// pressure `isa_pressure_psf(graded_alt_ft)` at `graded_alt_ft`.
fn compensated_sl_pressure_psf(graded_alt_ft: f64, isa_dev_c: f64) -> f64 {
    P0_PSF * (isa_pressure_psf(graded_alt_ft) / biased_pressure_psf(graded_alt_ft, isa_dev_c))
}

/// Applies a non-standard day (`isa_dev_c` != 0) via `atmosphere/delta-T` and
/// `atmosphere/P-sl-psf` rather than `atmosphere/override/*` or geometric-height
/// shifting. This keeps the vertical lapse of temperature, pressure, density, and
/// speed of sound realistic across landing, takeoff, climb, and descent while
/// matching both `P = P_isa(graded_alt_ft)` (`pressure-altitude == graded_alt_ft`)
/// and `T = T_isa(graded_alt_ft) + delta_T` exactly at `graded_alt_ft` (avoiding
/// troposphere temperature drift and keeping runway elevation aligned with the
/// card's pressure altitude). Call before `run_ic()`, then call
/// [`verify_atmosphere`] after `run_ic()` to catch models that untie or ignore
/// standard-atmosphere properties.
pub(super) fn apply_atmosphere(
    fdm: &mut Fdm,
    graded_alt_ft: f64,
    isa_dev_c: f64,
) -> Result<(), PackError> {
    if isa_dev_c.abs() <= 1e-6 {
        return Ok(());
    }
    let delta_t_r = 1.8 * isa_dev_c;
    let p_sl_psf = compensated_sl_pressure_psf(graded_alt_ft, isa_dev_c);
    for (prop, value, tol) in [
        ("atmosphere/delta-T", delta_t_r, 1e-3),
        ("atmosphere/P-sl-psf", p_sl_psf, 0.1),
    ] {
        if fdm.node(prop).map_err(fdm_err)?.is_none() {
            return Err(PackError::CalibrationRun {
                detail: format!("model lacks required property '{prop}' for ISA{isa_dev_c:+.1} C"),
            });
        }
        if !fdm.set_property(prop, value).map_err(fdm_err)? {
            return Err(PackError::CalibrationRun {
                detail: format!("property '{prop}' is read-only for ISA{isa_dev_c:+.1} C"),
            });
        }
        let actual = fdm.get_property(prop).map_err(fdm_err)?;
        if (actual - value).abs() > tol {
            return Err(PackError::CalibrationRun {
                detail: format!(
                    "property '{prop}' ignored ISA{isa_dev_c:+.1} C write (wanted {value:.3}, got {actual:.3})"
                ),
            });
        }
    }
    Ok(())
}

/// Verifies after `run_ic()` that the running atmosphere actually reflects
/// `isa_dev_c` at the aircraft's current altitude and `graded_alt_ft` pressure
/// calibration. Fails closed for Mars, MSIS, or overridden atmospheres that
/// silently ignore `atmosphere/delta-T` or `atmosphere/P-sl-psf`.
pub(super) fn verify_atmosphere(
    fdm: &mut Fdm,
    graded_alt_ft: f64,
    isa_dev_c: f64,
) -> Result<(), PackError> {
    if isa_dev_c.abs() <= 1e-6 {
        return Ok(());
    }
    let alt_ft = fdm.get_property("position/h-sl-ft").map_err(fdm_err)?;
    let actual_t = fdm.get_property("atmosphere/T-R").map_err(fdm_err)?;
    let actual_p = fdm.get_property("atmosphere/P-psf").map_err(fdm_err)?;
    let expected_t = isa_temperature_r(alt_ft, isa_dev_c);
    let scale = isa_pressure_psf(graded_alt_ft) / biased_pressure_psf(graded_alt_ft, isa_dev_c);
    let expected_p = biased_pressure_psf(alt_ft, isa_dev_c) * scale;
    if (actual_t - expected_t).abs() > 0.5
        || (actual_p - expected_p).abs() / expected_p.max(1.0) > 0.005
    {
        return Err(PackError::CalibrationRun {
            detail: format!(
                "atmosphere at {alt_ft:.0} ft ignored ISA{isa_dev_c:+.1} C \
                 (T={actual_t:.2} R vs {expected_t:.2} R, P={actual_p:.2} psf vs {expected_p:.2} psf)"
            ),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
