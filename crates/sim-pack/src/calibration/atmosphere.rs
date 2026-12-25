//! International Standard Atmosphere (troposphere and stratosphere) and
//! compressible subsonic airspeed conversions shared by every flight-test solver.

use jsbsim::Fdm;

use crate::PackError;
use crate::calibration::cruise::set_if_exists;

/// Standard sea-level temperature (°R, 288.15 K).
const T0_R: f64 = 518.67;
/// Standard sea-level pressure (psf).
const P0_PSF: f64 = 2_116.224;
/// Standard sea-level density (slug/ft³).
const RHO0_SLUG_FT3: f64 = 0.002_376_9;
/// Standard sea-level speed of sound (kt).
const A0_KT: f64 = 661.478_6;
/// Specific gas constant for dry air (ft·lbf / (slug·°R)).
const R_AIR: f64 = 1_716.56;
/// Troposphere temperature lapse rate (°R/ft).
const LAPSE_R_PER_FT: f64 = 0.003_566_16;
/// Tropopause pressure altitude (ft).
const TROPOPAUSE_FT: f64 = 36_089.24;
/// Stratosphere pressure scale height (ft).
const STRAT_SCALE_FT: f64 = 20_805.83;
/// Barometric exponent in the troposphere.
const BARO_EXP: f64 = 5.255_876_1;
/// Specific-heat ratio factor $(\gamma - 1) / 2$ for dry air.
const HALF_GAMMA_M1: f64 = 0.2;
/// Isentropic pressure-temperature exponent $\gamma / (\gamma - 1)$.
const GAMMA_OVER_GM1: f64 = 3.5;

/// Ambient temperature (°R) at pressure altitude `alt_ft` with ISA deviation `isa_dev_c` (°C).
pub(super) fn isa_temperature_r(alt_ft: f64, isa_dev_c: f64) -> f64 {
    let clamped = alt_ft.clamp(-2_000.0, 65_617.0);
    let base_r = if clamped <= TROPOPAUSE_FT {
        T0_R - LAPSE_R_PER_FT * clamped
    } else {
        T0_R - LAPSE_R_PER_FT * TROPOPAUSE_FT
    };
    (base_r + 1.8 * isa_dev_c).max(200.0)
}

/// Ambient static pressure (psf) at pressure altitude `alt_ft`.
pub(super) fn isa_pressure_psf(alt_ft: f64) -> f64 {
    let clamped = alt_ft.clamp(-2_000.0, 65_617.0);
    if clamped <= TROPOPAUSE_FT {
        let theta = (T0_R - LAPSE_R_PER_FT * clamped) / T0_R;
        P0_PSF * theta.powf(BARO_EXP)
    } else {
        let trop_theta = (T0_R - LAPSE_R_PER_FT * TROPOPAUSE_FT) / T0_R;
        let trop_p = P0_PSF * trop_theta.powf(BARO_EXP);
        trop_p * (-(clamped - TROPOPAUSE_FT) / STRAT_SCALE_FT).exp()
    }
}

/// Ambient air density (slug/ft³) at pressure altitude `alt_ft` and `isa_dev_c` (°C).
pub(super) fn isa_density_slug_ft3(alt_ft: f64, isa_dev_c: f64) -> f64 {
    isa_pressure_psf(alt_ft) / (R_AIR * isa_temperature_r(alt_ft, isa_dev_c))
}

/// Ratio $\sigma = \rho / \rho_0$ at pressure altitude `alt_ft` and `isa_dev_c` (°C).
#[allow(dead_code)]
pub(super) fn isa_density_ratio(alt_ft: f64, isa_dev_c: f64) -> f64 {
    isa_density_slug_ft3(alt_ft, isa_dev_c) / RHO0_SLUG_FT3
}

/// Speed of sound (kt) at pressure altitude `alt_ft` and `isa_dev_c` (°C).
pub(super) fn sound_speed_kt(alt_ft: f64, isa_dev_c: f64) -> f64 {
    A0_KT * (isa_temperature_r(alt_ft, isa_dev_c) / T0_R).sqrt()
}

/// Mach number corresponding to calibrated airspeed `kcas` at pressure altitude `alt_ft`.
pub(super) fn mach_from_kcas(kcas: f64, alt_ft: f64) -> f64 {
    let ratio = kcas.max(0.0) / A0_KT;
    let qc = P0_PSF * ((1.0 + HALF_GAMMA_M1 * ratio * ratio).powf(GAMMA_OVER_GM1) - 1.0);
    let p = isa_pressure_psf(alt_ft);
    (5.0 * ((qc / p + 1.0).powf(1.0 / GAMMA_OVER_GM1) - 1.0))
        .max(0.0)
        .sqrt()
}

/// Calibrated airspeed (KCAS) corresponding to `mach` at pressure altitude `alt_ft`.
pub(super) fn kcas_from_mach(mach: f64, alt_ft: f64) -> f64 {
    let m = mach.max(0.0);
    let p = isa_pressure_psf(alt_ft);
    let qc = p * ((1.0 + HALF_GAMMA_M1 * m * m).powf(GAMMA_OVER_GM1) - 1.0);
    A0_KT
        * (5.0 * ((qc / P0_PSF + 1.0).powf(1.0 / GAMMA_OVER_GM1) - 1.0))
            .max(0.0)
            .sqrt()
}

/// True airspeed (KTAS) corresponding to `kcas` at pressure altitude `alt_ft` and `isa_dev_c`.
pub(super) fn ktas_from_kcas(kcas: f64, alt_ft: f64, isa_dev_c: f64) -> f64 {
    mach_from_kcas(kcas, alt_ft) * sound_speed_kt(alt_ft, isa_dev_c)
}

/// True airspeed (KTAS) corresponding to `mach` at pressure altitude `alt_ft` and `isa_dev_c`.
#[allow(dead_code)]
pub(super) fn ktas_from_mach(mach: f64, alt_ft: f64, isa_dev_c: f64) -> f64 {
    mach.max(0.0) * sound_speed_kt(alt_ft, isa_dev_c)
}

/// Effective target calibrated airspeed (KCAS) honoring an optional Mach crossover cap.
pub(super) fn schedule_kcas(kcas: f64, mach_cap: Option<f64>, alt_ft: f64) -> f64 {
    match mach_cap {
        Some(m) if m.is_finite() && m > 0.0 => kcas.min(kcas_from_mach(m, alt_ft)),
        _ => kcas,
    }
}

/// Applies a non-standard day (`isa_dev_c` ≠ 0) via JSBSim's atmosphere override
/// properties. Leaves default ISA untouched when `isa_dev_c == 0.0`.
pub(super) fn apply_atmosphere(
    fdm: &mut Fdm,
    alt_ft: f64,
    isa_dev_c: f64,
) -> Result<(), PackError> {
    if isa_dev_c.abs() <= 1e-6 {
        return Ok(());
    }
    let temp_r = isa_temperature_r(alt_ft, isa_dev_c);
    let pressure_psf = isa_pressure_psf(alt_ft);
    let density = pressure_psf / (R_AIR * temp_r);
    set_if_exists(fdm, "atmosphere/override/temperature", temp_r)?;
    set_if_exists(fdm, "atmosphere/override/pressure", pressure_psf)?;
    set_if_exists(fdm, "atmosphere/override/density", density)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isa_sea_level_tropopause_and_stratosphere_match_standard_values() {
        assert!((isa_temperature_r(0.0, 0.0) - 518.67).abs() < 0.05);
        assert!((isa_pressure_psf(0.0) - 2_116.224).abs() < 0.5);
        assert!((isa_density_ratio(0.0, 0.0) - 1.0).abs() < 0.001);
        assert!((isa_temperature_r(TROPOPAUSE_FT, 0.0) - 389.97).abs() < 0.1);
        assert!((isa_temperature_r(45_000.0, 0.0) - 389.97).abs() < 0.1);
        // Standard atmosphere density ratio at 45,000 ft is ~0.194.
        assert!((isa_density_ratio(45_000.0, 0.0) - 0.194).abs() < 0.003);
        // ISA + 20 C warms by 36 R and lowers density accordingly.
        let hot_t = isa_temperature_r(0.0, 20.0);
        assert!((hot_t - 554.67).abs() < 0.05);
        assert!(isa_density_ratio(0.0, 20.0) < 0.94);
    }

    #[test]
    fn compressible_cas_mach_and_tas_round_trip() {
        for (alt_ft, mach) in [(0.0, 0.30), (25_000.0, 0.65), (41_000.0, 0.75)] {
            let cas = kcas_from_mach(mach, alt_ft);
            let recovered_mach = mach_from_kcas(cas, alt_ft);
            assert!(
                (recovered_mach - mach).abs() < 1e-6,
                "alt={alt_ft} mach={mach} got={recovered_mach}"
            );
            let tas_from_cas = ktas_from_kcas(cas, alt_ft, 0.0);
            let tas_from_m = ktas_from_mach(mach, alt_ft, 0.0);
            assert!((tas_from_cas - tas_from_m).abs() < 1e-4);
        }
        assert!(
            (schedule_kcas(300.0, Some(0.65), 35_000.0) - kcas_from_mach(0.65, 35_000.0)).abs()
                < 1e-6
        );
        assert!((schedule_kcas(200.0, Some(0.75), 10_000.0) - 200.0).abs() < 1e-6);
    }
}
