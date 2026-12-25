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

/// Effective target calibrated airspeed (KCAS) honoring an optional Mach crossover cap.
pub(super) fn schedule_kcas(kcas: f64, mach_cap: Option<f64>, alt_ft: f64) -> f64 {
    match mach_cap {
        Some(m) if m.is_finite() && m > 0.0 => kcas.min(kcas_from_mach(m, alt_ft)),
        _ => kcas,
    }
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
mod tests {
    use super::*;
    use jsbsim::MemoryResolver;

    /// Standard sea-level density (slug/ft³).
    const RHO0_SLUG_FT3: f64 = P0_PSF / (R_AIR * T0_R);

    fn isa_density_slug_ft3(alt_ft: f64, isa_dev_c: f64) -> f64 {
        isa_pressure_psf(alt_ft) / (R_AIR * isa_temperature_r(alt_ft, isa_dev_c))
    }

    fn isa_density_ratio(alt_ft: f64, isa_dev_c: f64) -> f64 {
        isa_density_slug_ft3(alt_ft, isa_dev_c) / RHO0_SLUG_FT3
    }

    fn ktas_from_mach(mach: f64, alt_ft: f64, isa_dev_c: f64) -> f64 {
        mach.max(0.0) * sound_speed_kt(alt_ft, isa_dev_c)
    }

    const BOX_XML: &str = r#"<fdm_config name="box">
      <metrics/>
      <mass_balance>
        <ixx>10</ixx><iyy>10</iyy><izz>10</izz><emptywt>100</emptywt>
        <location name="CG" unit="IN"><x>0</x><y>0</y><z>0</z></location>
      </mass_balance>
      <ground_reactions/>
      PLANET
    </fdm_config>"#;

    const MARS_XML: &str = r#"<planet name="Mars">
      <equatorial_radius unit="KM">3396.2</equatorial_radius>
      <polar_radius unit="KM">3376.2</polar_radius>
      <rotation_rate unit="RAD/SEC">7.0882E-5</rotation_rate>
      <GM unit="M3/SEC2">4.2828372E13</GM>
      <J2>1.9605E-3</J2>
      <atmosphere model="Mars"/>
    </planet>"#;

    const MSIS_XML: &str = r#"<planet name="Earth">
      <atmosphere model="MSIS">
        <day>172</day>
        <utc>29000</utc>
      </atmosphere>
    </planet>"#;

    fn box_fdm(planet_tag: &str) -> Fdm {
        let mut r = MemoryResolver::new();
        r.insert(
            "aircraft/box/box.xml",
            BOX_XML.replace("PLANET", planet_tag),
        );
        r.insert("aircraft/box/mars.xml", MARS_XML);
        r.insert("aircraft/box/msis.xml", MSIS_XML);
        let mut fdm = Fdm::new().unwrap();
        fdm.set_property("simulation/models/FGAerodynamics/enabled", 0.0)
            .unwrap();
        fdm.load_model(&r, "aircraft", "box").unwrap();
        fdm
    }

    #[test]
    fn isa_sea_level_tropopause_and_stratosphere_match_standard_values() {
        assert!((isa_temperature_r(0.0, 0.0) - 518.67).abs() < 0.05);
        assert!((isa_pressure_psf(0.0) - 2_116.228).abs() < 0.5);
        assert!((isa_density_ratio(0.0, 0.0) - 1.0).abs() < 0.001);
        assert!((isa_temperature_r(36_152.0, 0.0) - 389.97).abs() < 0.1);
        assert!((isa_temperature_r(45_000.0, 0.0) - 389.97).abs() < 0.1);
        assert!((isa_density_ratio(45_000.0, 0.0) - 0.194).abs() < 0.003);
        let hot_t = isa_temperature_r(0.0, 20.0);
        assert!((hot_t - 554.67).abs() < 0.05);
        assert!(isa_density_ratio(0.0, 20.0) < 0.94);
    }

    #[test]
    fn compressible_cas_mach_and_tas_round_trip() {
        for (alt_ft, mach) in [(0.0, 0.30), (25_000.0, 0.65), (41_000.0, 0.75)] {
            let cas = kcas_from_mach(mach, alt_ft);
            let recovered_mach = mach_from_kcas(cas, alt_ft);
            assert!((recovered_mach - mach).abs() < 1e-6);
            assert!(
                (ktas_from_kcas(cas, alt_ft, 0.0) - ktas_from_mach(mach, alt_ft, 0.0)).abs() < 1e-4
            );
        }
        assert!(
            (schedule_kcas(300.0, Some(0.65), 35_000.0) - kcas_from_mach(0.65, 35_000.0)).abs()
                < 1e-6
        );
        assert!((schedule_kcas(200.0, Some(0.75), 10_000.0) - 200.0).abs() < 1e-6);
    }

    #[test]
    fn jsbsim_density_and_sound_speed_match_closed_formula_at_sl_and_fl410() {
        for alt_ft in [0.0, 41_000.0] {
            for isa_dev_c in [0.0, 20.0, -20.0] {
                let mut fdm = box_fdm("");
                apply_atmosphere(&mut fdm, alt_ft, isa_dev_c).unwrap();
                fdm.set_property("ic/h-sl-ft", alt_ft).unwrap();
                fdm.set_property("ic/terrain-elevation-ft", -1_000.0)
                    .unwrap();
                fdm.run_ic().unwrap();
                verify_atmosphere(&mut fdm, alt_ft, isa_dev_c).unwrap();
                let rho = fdm.get_property("atmosphere/rho-slugs_ft3").unwrap();
                let a_fps = fdm.get_property("atmosphere/a-fps").unwrap();
                let p_alt = fdm.get_property("atmosphere/pressure-altitude").unwrap();
                let exp_rho = isa_density_slug_ft3(alt_ft, isa_dev_c);
                let exp_a = (GAMMA * R_AIR * isa_temperature_r(alt_ft, isa_dev_c)).sqrt();
                assert!(
                    (rho - exp_rho).abs() / exp_rho < 1e-4,
                    "alt={alt_ft} dev={isa_dev_c} rho={rho} exp={exp_rho}"
                );
                assert!(
                    (a_fps - exp_a).abs() / exp_a < 1e-4,
                    "alt={alt_ft} dev={isa_dev_c} a={a_fps} exp={exp_a}"
                );
                assert!(
                    (p_alt - alt_ft).abs() < 1.0,
                    "alt={alt_ft} dev={isa_dev_c} p_alt={p_alt}"
                );
            }
        }
    }

    #[test]
    fn warm_day_landing_lapses_from_approach_to_runway() {
        let mut fdm = box_fdm("");
        let runway_ft = 5_000.0;
        apply_atmosphere(&mut fdm, runway_ft, 20.0).unwrap();
        fdm.set_property("ic/h-sl-ft", runway_ft + 550.0).unwrap();
        fdm.set_property("ic/terrain-elevation-ft", runway_ft)
            .unwrap();
        fdm.run_ic().unwrap();
        verify_atmosphere(&mut fdm, runway_ft, 20.0).unwrap();
        let t_approach = fdm.get_property("atmosphere/T-R").unwrap();
        let rho_approach = fdm.get_property("atmosphere/rho-slugs_ft3").unwrap();
        fdm.set_property("ic/h-sl-ft", runway_ft).unwrap();
        fdm.run_ic().unwrap();
        verify_atmosphere(&mut fdm, runway_ft, 20.0).unwrap();
        let t_runway = fdm.get_property("atmosphere/T-R").unwrap();
        let rho_runway = fdm.get_property("atmosphere/rho-slugs_ft3").unwrap();
        assert!(((t_runway - t_approach) - 1.96).abs() < 0.05);
        assert!(rho_approach < rho_runway);
        let exp_rho = isa_density_slug_ft3(runway_ft, 20.0);
        assert!((rho_runway - exp_rho).abs() / exp_rho < 1e-4);
    }

    #[test]
    fn non_standard_atmosphere_fails_closed_for_nonzero_isa_dev() {
        for planet_tag in [r#"<planet file="mars"/>"#, r#"<planet file="msis"/>"#] {
            let mut fdm = box_fdm(planet_tag);
            apply_atmosphere(&mut fdm, 0.0, 0.0).unwrap();
            fdm.set_property("ic/h-sl-ft", 0.0).unwrap();
            fdm.run_ic().unwrap();
            verify_atmosphere(&mut fdm, 0.0, 0.0).unwrap();
            let err = apply_atmosphere(&mut fdm, 0.0, 20.0).and_then(|()| {
                fdm.set_property("ic/h-sl-ft", 0.0).map_err(fdm_err)?;
                fdm.run_ic().map_err(fdm_err)?;
                verify_atmosphere(&mut fdm, 0.0, 20.0)
            });
            match err {
                Err(PackError::CalibrationRun { detail }) => assert!(
                    detail.contains("ISA+20"),
                    "{planet_tag} failed for unrelated reason: {detail}"
                ),
                other => panic!("{planet_tag} should fail closed on ISA+20, got {other:?}"),
            }
        }
    }
}
