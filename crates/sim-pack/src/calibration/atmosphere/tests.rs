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

fn closed_mach_accel_factor(mach: f64, above_tropopause: bool) -> f64 {
    if above_tropopause {
        1.0
    } else {
        1.0 + 0.5 * GAMMA * mach * mach * R_AIR * LAPSE_R_PER_FT / G0
    }
}

fn closed_cas_accel_factor(mach: f64, above_tropopause: bool) -> f64 {
    let m2 = mach * mach;
    let phi = ((1.0 + HALF_GAMMA_M1 * m2).powf(GAMMA_OVER_GM1) - 1.0)
        / (0.7 * m2 * (1.0 + HALF_GAMMA_M1 * m2).powf(GAMMA_OVER_GM1 - 1.0));
    let lapse = if above_tropopause {
        0.0
    } else {
        R_AIR * LAPSE_R_PER_FT / G0
    };
    1.0 + 0.5 * GAMMA * m2 * (phi + lapse)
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
        (schedule_kcas(300.0, Some(0.65), 35_000.0) - kcas_from_mach(0.65, 35_000.0)).abs() < 1e-6
    );
    assert!((schedule_kcas(200.0, Some(0.75), 10_000.0) - 200.0).abs() < 1e-6);
}

#[test]
fn acceleration_factor_matches_closed_formulas_cas_and_mach() {
    for (alt_ft, above_trop) in [(10_000.0, false), (25_000.0, false), (41_000.0, true)] {
        for mach in [0.25, 0.60] {
            for isa_dev_c in [0.0, 20.0] {
                let kcas = kcas_from_mach(mach, alt_ft);
                let got_cas = schedule_accel_factor(kcas, None, alt_ft, isa_dev_c, true);
                let exp_cas = closed_cas_accel_factor(mach, above_trop);
                assert!(
                    (got_cas - exp_cas).abs() < 1.5e-3,
                    "CAS alt={alt_ft} M={mach} dev={isa_dev_c}: got={got_cas:.6} exp={exp_cas:.6}"
                );
                let got_mach = schedule_accel_factor(999.0, Some(mach), alt_ft, isa_dev_c, false);
                let exp_mach = closed_mach_accel_factor(mach, above_trop);
                assert!(
                    (got_mach - exp_mach).abs() < 1.5e-3,
                    "Mach alt={alt_ft} M={mach} dev={isa_dev_c}: got={got_mach:.6} exp={exp_mach:.6}"
                );
            }
        }
    }
}

#[test]
fn acceleration_factor_crossover_picks_direction_side() {
    // Solve pressure altitude where 260 KCAS meets Mach 0.70.
    let (mut lo, mut hi) = (20_000.0_f64, 40_000.0_f64);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if kcas_from_mach(0.70, mid) > 260.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let xover_ft = 0.5 * (lo + hi);
    let f_climb = schedule_accel_factor(260.0, Some(0.70), xover_ft, 0.0, true);
    let f_desc = schedule_accel_factor(260.0, Some(0.70), xover_ft, 0.0, false);
    assert!((f_climb - closed_mach_accel_factor(0.70, false)).abs() < 2e-3);
    assert!((f_desc - closed_cas_accel_factor(0.70, false)).abs() < 2e-3);
    assert!(f_climb < 1.0 && f_desc > 1.2);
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
