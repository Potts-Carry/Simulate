use mbd_core::GasComposition;
use sim_atmosphere::{AtmosphereSample, WeatherState};

use super::*;
use crate::IcingEffects;

const PA_TO_PSF: f64 = 0.020_885_434_233_15;
const POUNDS_PER_KG: f64 = 2.204_622_621_848_775_7;

fn config<'a>(files: &'a MemoryResolver, model: &'a str) -> JsbsimFdmConfig<'a> {
    JsbsimFdmConfig {
        resolver: files,
        aircraft_path: JSBSIM_AIRCRAFT_PATH,
        model,
        period: JSBSIM_DEFAULT_PERIOD,
        initial: start(),
        heading_rad: 0.0,
        speed_m_s: CRUISE_M_S,
        alpha_rad: CRUISE_ALPHA_RAD,
        engine_start: EngineStartMode::Running,
    }
}

fn retractable_c172_xml() -> String {
    C172_XML.replace(
        "<retractable> 0 </retractable>",
        "<retractable> 1 </retractable>",
    )
}

#[test]
fn default_start_conditions_match_new_bit_for_bit() {
    let files = c172_resolver();
    let cfg = config(&files, JSBSIM_C172_MODEL);
    let default_start = StartConditions::default();

    let mut plain = JsbsimFdmBlock::new(&cfg).unwrap();
    let mut with_start = JsbsimFdmBlock::new_with_start(&cfg, &default_start).unwrap();
    assert_eq!(bits(&plain.output()), bits(&with_start.output()));
    assert_eq!(plain.snapshot(), with_start.snapshot());

    run(&mut plain, 120, cruise());
    run(&mut with_start, 120, cruise());
    assert_eq!(bits(&plain.output()), bits(&with_start.output()));
    assert_eq!(plain.snapshot(), with_start.snapshot());

    let terrain = JsbsimFdmBlock::new_on_terrain(&cfg, 120.0).unwrap();
    let terrain_start =
        JsbsimFdmBlock::new_on_terrain_with_start(&cfg, 120.0, &default_start).unwrap();
    assert_eq!(bits(&terrain.output()), bits(&terrain_start.output()));
    assert_eq!(terrain.snapshot(), terrain_start.snapshot());
}

#[test]
fn non_standard_day_changes_temperature_pressure_and_density_from_step_zero() {
    let files = c172_resolver();
    let cfg = config(&files, JSBSIM_C172_MODEL);

    let mut std_day = JsbsimFdmBlock::new(&cfg).unwrap();
    let mut hot = JsbsimFdmBlock::new_with_start(
        &cfg,
        &StartConditions {
            isa_temp_offset_k: Some(20.0),
            sea_level_pressure_pa: Some(98_000.0),
            ..StartConditions::default()
        },
    )
    .unwrap();
    let mut cold = JsbsimFdmBlock::new_with_start(
        &cfg,
        &StartConditions {
            isa_temp_offset_k: Some(-15.0),
            sea_level_pressure_pa: Some(103_500.0),
            ..StartConditions::default()
        },
    )
    .unwrap();

    let prop = |b: &mut JsbsimFdmBlock, name| b.fdm.get_property(name).unwrap();
    let (std_t, hot_t, cold_t) = (
        prop(&mut std_day, "atmosphere/T-R"),
        prop(&mut hot, "atmosphere/T-R"),
        prop(&mut cold, "atmosphere/T-R"),
    );
    assert!((hot_t - (std_t + 36.0)).abs() < 1e-6);
    assert!((cold_t - (std_t - 27.0)).abs() < 1e-6);
    assert!((prop(&mut hot, "atmosphere/P-sl-psf") - 98_000.0 * PA_TO_PSF).abs() < 1e-6);
    assert!((prop(&mut cold, "atmosphere/P-sl-psf") - 103_500.0 * PA_TO_PSF).abs() < 1e-6);
    let (std_p, hot_p, cold_p) = (
        prop(&mut std_day, "atmosphere/P-psf"),
        prop(&mut hot, "atmosphere/P-psf"),
        prop(&mut cold, "atmosphere/P-psf"),
    );
    assert!(hot_p < std_p);
    assert!(cold_p > std_p);
    let (std_rho, hot_rho, cold_rho) = (
        prop(&mut std_day, "atmosphere/rho-slugs_ft3"),
        prop(&mut hot, "atmosphere/rho-slugs_ft3"),
        prop(&mut cold, "atmosphere/rho-slugs_ft3"),
    );
    assert!(hot_rho < std_rho);
    assert!(cold_rho > std_rho);
    let (std_da, hot_da, cold_da) = (
        prop(&mut std_day, "atmosphere/density-altitude"),
        prop(&mut hot, "atmosphere/density-altitude"),
        prop(&mut cold, "atmosphere/density-altitude"),
    );
    assert!(hot_da > std_da);
    assert!(cold_da < std_da);
}

#[test]
fn fuel_per_tank_sets_contents_mass_and_lateral_cg_from_step_zero() {
    let files = c172_resolver();
    let cfg = config(&files, JSBSIM_C172_MODEL);
    let mut baseline = JsbsimFdmBlock::new(&cfg).unwrap();
    let default_t1_lbs = baseline
        .fdm
        .get_property("propulsion/tank[1]/contents-lbs")
        .unwrap();

    let mut asym = JsbsimFdmBlock::new_with_start(
        &cfg,
        &StartConditions {
            fuel_tanks_kg: vec![(0, 20.0), (1, 70.0)],
            ..StartConditions::default()
        },
    )
    .unwrap();
    assert!(
        (asym
            .fdm
            .get_property("propulsion/tank[0]/contents-lbs")
            .unwrap()
            - 20.0 * POUNDS_PER_KG)
            .abs()
            < 1e-6
    );
    assert!(
        (asym
            .fdm
            .get_property("propulsion/tank[1]/contents-lbs")
            .unwrap()
            - 70.0 * POUNDS_PER_KG)
            .abs()
            < 1e-6
    );
    assert!(
        (asym.articulation().gauges.fuel_tanks_lbs[0].unwrap() - 20.0 * POUNDS_PER_KG).abs() < 1e-6
    );
    assert!(
        (asym.articulation().gauges.fuel_tanks_lbs[1].unwrap() - 70.0 * POUNDS_PER_KG).abs() < 1e-6
    );
    let expected_delta_kg = (20.0 + 70.0) - (2.0 * default_t1_lbs / POUNDS_PER_KG);
    assert!(
        ((asym.articulation().gross_mass_kg - baseline.articulation().gross_mass_kg)
            - expected_delta_kg)
            .abs()
            < 1e-4
    );
    assert!(asym.cg_structural_in().y > baseline.cg_structural_in().y + 1.0);

    run(&mut asym, 60, cruise());
    assert!(asym.cg_structural_in().y > baseline.cg_structural_in().y + 1.0);

    let mut left_only = JsbsimFdmBlock::new_with_start(
        &cfg,
        &StartConditions {
            fuel_tanks_kg: vec![(0, 25.0)],
            ..StartConditions::default()
        },
    )
    .unwrap();
    assert!(
        (left_only
            .fdm
            .get_property("propulsion/tank[0]/contents-lbs")
            .unwrap()
            - 25.0 * POUNDS_PER_KG)
            .abs()
            < 1e-6
    );
    assert!(
        (left_only
            .fdm
            .get_property("propulsion/tank[1]/contents-lbs")
            .unwrap()
            - default_t1_lbs)
            .abs()
            < 1e-6
    );
}

fn check_payload_weights(block: &mut JsbsimFdmBlock, expected_lbs: [f64; 3]) {
    for (idx, expected) in expected_lbs.into_iter().enumerate() {
        let actual = block
            .fdm
            .get_property(&format!("inertia/pointmass-weight-lbs[{idx}]"))
            .unwrap();
        assert!(
            (actual - expected).abs() < 1e-6,
            "station {idx}: {actual} vs {expected}"
        );
    }
}

#[test]
fn payload_per_station_sets_weight_cg_and_icing_baseline() {
    let files = c172_resolver();
    let cfg = config(&files, JSBSIM_C172_MODEL);
    let mut baseline = JsbsimFdmBlock::new(&cfg).unwrap();
    let mut pm = |idx| {
        baseline
            .fdm
            .get_property(&format!("inertia/pointmass-weight-lbs[{idx}]"))
            .unwrap()
    };
    let (default_s0, default_s1, default_s2) = (pm(0), pm(1), pm(2));

    let mut loaded = JsbsimFdmBlock::new_with_start(
        &cfg,
        &StartConditions {
            payload_kg: vec![(0, 80.0), (2, 45.0)],
            ..StartConditions::default()
        },
    )
    .unwrap();
    check_payload_weights(
        &mut loaded,
        [80.0 * POUNDS_PER_KG, default_s1, 45.0 * POUNDS_PER_KG],
    );
    let delta_lbs = (80.0 + 45.0) * POUNDS_PER_KG - (default_s0 + default_s2);
    let actual_lbs = loaded.fdm.get_property("inertia/weight-lbs").unwrap();
    let base_lbs = baseline.fdm.get_property("inertia/weight-lbs").unwrap();
    assert!((actual_lbs - (base_lbs + delta_lbs)).abs() < 1e-4);
    assert!(loaded.cg_structural_in().x > baseline.cg_structural_in().x + 0.5);

    let sample = AtmosphereSample {
        temperature_k: 270.15,
        pressure_pa: 90_000.0,
        density_kg_m3: 1.16,
        speed_of_sound_m_s: 329.5,
        wind_ned_m_s: DVec3::ZERO,
        composition: GasComposition::earth_dry_air(),
        weather: WeatherState::CLEAR,
    };
    let iced = IcingEffects {
        wing_ice_mass_kg: 10.0,
        ..IcingEffects::NONE
    };
    loaded.apply_weather(&sample, DVec3::ZERO, &iced).unwrap();
    check_payload_weights(
        &mut loaded,
        [90.0 * POUNDS_PER_KG, default_s1, 45.0 * POUNDS_PER_KG],
    );
}

#[test]
fn gear_up_start_condition_retracted_from_step_zero_and_through_trim() {
    let mut files = c172_resolver();
    files.insert("aircraft/retract/retract.xml", retractable_c172_xml());
    let cfg = config(&files, "retract");

    let mut block = JsbsimFdmBlock::new_with_start(
        &cfg,
        &StartConditions {
            gear_down: Some(false),
            ..StartConditions::default()
        },
    )
    .unwrap();
    let check_up = |b: &mut JsbsimFdmBlock| {
        assert_eq!(b.fdm.get_property("gear/gear-cmd-norm").unwrap(), 0.0);
        assert_eq!(b.fdm.get_property("gear/gear-pos-norm").unwrap(), 0.0);
        for leg in 0..3 {
            assert_eq!(
                b.fdm
                    .get_property(&format!("gear/unit[{leg}]/pos-norm"))
                    .unwrap(),
                0.0
            );
        }
        assert!(!b.system_controls().gear_down);
        assert_eq!(b.articulation().gear_pos_norm, 0.0);
    };
    check_up(&mut block);

    run(&mut block, 60, cruise());
    check_up(&mut block);

    let mut trimmed = JsbsimFdmBlock::new_with_start(
        &cfg,
        &StartConditions {
            gear_down: Some(false),
            ..StartConditions::default()
        },
    )
    .unwrap();
    let _ = trimmed.trim_level_flight().unwrap();
    check_up(&mut trimmed);
}

#[test]
fn flaps_start_condition_deployed_from_step_zero_without_slewing() {
    let files = c172_resolver();
    let cfg = config(&files, JSBSIM_C172_MODEL);

    let mut clean = JsbsimFdmBlock::new(&cfg).unwrap();
    let mut flaps = JsbsimFdmBlock::new_with_start(
        &cfg,
        &StartConditions {
            flaps_norm: Some(0.5),
            ..StartConditions::default()
        },
    )
    .unwrap();
    let check_flaps = |b: &mut JsbsimFdmBlock| {
        assert_eq!(b.fdm.get_property("fcs/flap-cmd-norm").unwrap(), 0.5);
        assert_eq!(b.fdm.get_property("fcs/flap-pos-norm").unwrap(), 0.5);
        assert!((b.articulation().flap_deg - 15.0).abs() < 1e-6);
        assert_eq!(b.system_controls().flaps_norm, 0.5);
    };
    check_flaps(&mut flaps);

    run(&mut flaps, 60, cruise());
    check_flaps(&mut flaps);

    let mut trimmed_flaps = JsbsimFdmBlock::new_with_start(
        &cfg,
        &StartConditions {
            flaps_norm: Some(0.5),
            ..StartConditions::default()
        },
    )
    .unwrap();
    let clean_trim = clean.trim_level_flight().unwrap();
    let flaps_trim = trimmed_flaps.trim_level_flight().unwrap();
    check_flaps(&mut trimmed_flaps);
    assert!(
        (flaps_trim.pitch - clean_trim.pitch).abs() > 0.01
            || (flaps_trim.throttle - clean_trim.throttle).abs() > 0.01,
        "clean={clean_trim:?} flaps={flaps_trim:?}"
    );
}

fn invalid_cases() -> Vec<StartConditions> {
    let sc = |f: fn(&mut StartConditions)| {
        let mut s = StartConditions::default();
        f(&mut s);
        s
    };
    vec![
        sc(|s| s.isa_temp_offset_k = Some(f64::NAN)),
        sc(|s| s.isa_temp_offset_k = Some(-150.0)),
        sc(|s| s.isa_temp_offset_k = Some(150.0)),
        sc(|s| s.sea_level_pressure_pa = Some(0.0)),
        sc(|s| s.sea_level_pressure_pa = Some(-1.0)),
        sc(|s| s.sea_level_pressure_pa = Some(1_013.25)),
        sc(|s| s.sea_level_pressure_pa = Some(f64::NAN)),
        sc(|s| s.fuel_tanks_kg = vec![(0, -1.0)]),
        sc(|s| s.fuel_tanks_kg = vec![(0, f64::NAN)]),
        sc(|s| s.fuel_tanks_kg = vec![(0, 10.0), (0, 20.0)]),
        sc(|s| s.fuel_tanks_kg = vec![(99, 10.0)]),
        sc(|s| s.fuel_tanks_kg = vec![(0, 500.0)]),
        sc(|s| s.payload_kg = vec![(0, -5.0)]),
        sc(|s| s.payload_kg = vec![(0, f64::NAN)]),
        sc(|s| s.payload_kg = vec![(0, 10.0), (0, 20.0)]),
        sc(|s| s.payload_kg = vec![(99, 10.0)]),
        sc(|s| s.flaps_norm = Some(-0.1)),
        sc(|s| s.flaps_norm = Some(1.1)),
        sc(|s| s.flaps_norm = Some(f64::NAN)),
    ]
}

#[test]
fn invalid_start_conditions_are_refused() {
    let files = c172_resolver();
    let cfg = config(&files, JSBSIM_C172_MODEL);
    for case in invalid_cases() {
        let err = JsbsimFdmBlock::new_with_start(&cfg, &case).unwrap_err();
        assert!(
            matches!(err, BlockError::InputOutOfRange { .. }),
            "expected InputOutOfRange for {case:?}, got {err:?}"
        );
    }
}

#[test]
fn snapshot_restore_replays_bit_identically_with_start_conditions() {
    let mut files = c172_resolver();
    files.insert("aircraft/retract/retract.xml", retractable_c172_xml());
    let cfg = config(&files, "retract");
    let custom = StartConditions {
        isa_temp_offset_k: Some(12.5),
        sea_level_pressure_pa: Some(99_800.0),
        fuel_tanks_kg: vec![(0, 35.0), (1, 55.0)],
        payload_kg: vec![(0, 90.0), (1, 40.0), (2, 15.0)],
        gear_down: Some(false),
        flaps_norm: Some(0.5),
    };
    let mut block = JsbsimFdmBlock::new_with_start(&cfg, &custom).unwrap();
    let busy = ControlInputs {
        roll: 0.1,
        pitch: 0.05,
        yaw: -0.02,
        throttle: 0.65,
    };
    run(&mut block, 120, busy);
    let saved = block.snapshot();

    run(&mut block, 120, busy);
    let first = (bits(&block.output()), block.snapshot());
    assert_ne!(saved, first.1);

    block.restore(&saved);
    assert_eq!(bits(&block.output()), bits(&saved.output));
    run(&mut block, 120, busy);
    assert_eq!(bits(&block.output()), first.0);
    assert_eq!(block.snapshot(), first.1);
}
