//! Integration tests for turbine-powered and transport-category test cards
//! using a generic, synthetic twin-turbofan JSBSim package defined in memory.

#[path = "jet_test_card/fixture.rs"]
mod fixture;

use std::collections::BTreeMap;

use fixture::{AIRCRAFT_XML, THRUSTER_XML, TURBINE_XML};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use sim_pack::{
    CALIBRATION_SUITE_ASSET, CalibrationSuite, LoadedSyspack, MemoryPackageSource,
    evaluate_package, evaluate_package_against,
};

fn digest(bytes: &[u8]) -> Value {
    let mut h = Sha256::new();
    h.update(bytes);
    let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    json!({ "sha256": hex, "size_bytes": bytes.len() })
}

fn jet_card_json() -> Value {
    json!({
        "type_designator": "GJET",
        "reference_document": "Generic twin-turbofan synthetic test card",
        "rated_bhp": null,
        "tail_profile": null,
        "tolerances": {
            "stall_kt": 3.0,
            "climb_fpm": 500.0,
            "cruise_ktas": 15.0,
            "cruise_gph": 100.0,
            "cruise_pct_bhp": 10.0,
            "takeoff_pct": 25.0,
            "cruise_pph": 400.0,
            "landing_pct": 25.0,
            "descent_fpm": 600.0
        },
        "static_thrust": {
            "pressure_alt_ft": 0.0,
            "isa_dev_c": 0.0,
            "throttle_norm": 1.0,
            "min_thrust_lbf": 3500.0,
            "max_thrust_lbf": 4500.0,
            "per_engine": true,
            "min_n1_pct": 95.0,
            "max_n1_pct": 101.0
        },
        "stalls": [
            { "label": "Clean gear up", "flap_deg": 0.0, "flap_norm": 0.0, "bank_deg": 0.0, "gross_mass_kg": 7711.0, "target_kias": null, "target_kcas": 106.0, "gear_down": false },
            { "label": "Approach flap gear up", "flap_deg": 15.0, "flap_norm": 0.43, "bank_deg": 0.0, "gross_mass_kg": 7711.0, "target_kias": null, "target_kcas": 100.0, "gear_down": false },
            { "label": "Landing flap gear down", "flap_deg": 35.0, "flap_norm": 1.0, "bank_deg": 0.0, "gross_mass_kg": 7711.0, "target_kias": null, "target_kcas": 93.0, "gear_down": true }
        ],
        "climb_points": [
            { "pressure_alt_ft": 10000.0, "gross_mass_kg": 7711.0, "climb_kcas": 220.0, "target_kias": 220.0, "lean_best_power": false, "target_fpm": 4100.0, "climb_mach": 0.65, "target_n1_pct": 92.0 },
            { "pressure_alt_ft": 0.0, "gross_mass_kg": 7711.0, "climb_kcas": 125.0, "target_kias": 125.0, "lean_best_power": false, "target_fpm": 1220.0, "flap_norm": 0.43, "gear_down": true, "engines_inoperative": 1, "isa_dev_c": 15.0, "target_gradient_pct": 9.3 }
        ],
        "cruise_points": [
            { "pressure_alt_ft": 35000.0, "gross_mass_kg": 7711.0, "target_rpm": null, "fixed_throttle": null, "target_pct_bhp": null, "target_ktas": 415.0, "target_gph": null, "target_mach": 0.72, "target_pph": 1125.0 },
            { "pressure_alt_ft": 41000.0, "gross_mass_kg": 7711.0, "target_rpm": null, "fixed_throttle": null, "target_pct_bhp": null, "target_ktas": 393.0, "target_gph": null, "target_n1_pct": 95.0, "target_mach": 0.75, "target_pph": 1125.0 }
        ],
        "takeoff_points": [
            { "label": "Part 25 35 ft dry SL ISA+15", "pressure_alt_ft": 0.0, "isa_dev_c": 15.0, "gross_mass_kg": 7711.0, "flap_norm": 0.43, "lift_off_kcas": 115.0, "obstacle_kcas": 122.0, "target_ground_roll_ft": 2500.0, "target_total_50ft_ft": 3200.0, "screen_ft": 35.0, "retract_gear_after_liftoff": true }
        ],
        "landing_points": [
            { "label": "Dry SL landing with speed brakes", "pressure_alt_ft": 0.0, "gross_mass_kg": 7711.0, "flap_norm": 1.0, "vref_kcas": 115.0, "screen_ft": 50.0, "brake_delay_s": 1.0, "use_speed_brakes": true, "target_total_ft": 2100.0 }
        ],
        "descent_points": [
            { "label": "Clean idle descent FL300", "pressure_alt_ft": 30000.0, "gross_mass_kg": 7711.0, "descent_kcas": 260.0, "descent_mach": 0.70, "throttle_norm": 0.0, "speed_brake_norm": 0.0, "target_fpm": 2990.0, "min_fpm_only": true },
            { "label": "Speed-brake idle descent FL300", "pressure_alt_ft": 30000.0, "gross_mass_kg": 7711.0, "descent_kcas": 260.0, "descent_mach": 0.70, "throttle_norm": 0.0, "speed_brake_norm": 1.0, "target_fpm": 6950.0, "min_fpm_only": true }
        ],
        "empirical_segments": []
    })
}

fn build_generic_jet_package(card: &Value) -> Result<LoadedSyspack, Box<dyn std::error::Error>> {
    let mut assets = BTreeMap::new();
    let card_bytes = serde_json::to_vec_pretty(card)?;
    assets.insert(
        "fdm/generic_twin_jet.xml".to_owned(),
        AIRCRAFT_XML.as_bytes().to_vec(),
    );
    assets.insert(
        "fdm/engines/generic_turbofan.xml".to_owned(),
        TURBINE_XML.as_bytes().to_vec(),
    );
    assets.insert(
        "fdm/engines/generic_direct.xml".to_owned(),
        THRUSTER_XML.as_bytes().to_vec(),
    );
    assets.insert(CALIBRATION_SUITE_ASSET.to_owned(), card_bytes);
    let mut manifest_assets = serde_json::Map::new();
    for (k, v) in &assets {
        manifest_assets.insert(k.clone(), digest(v));
    }
    let manifest = json!({
        "schema_version": 3,
        "id": "generic-twin-jet",
        "name": "Generic Twin Turbofan",
        "version": "1.0.0",
        "kind": "FixedWing",
        "assets": manifest_assets,
        "components": [{
            "key": "airframe",
            "name": "Airframe",
            "parent": null,
            "translation_m": [0.0, 0.0, 0.0],
            "dry_mass_kg": 4989.5,
            "dry_inertia_body": [[16270.0, 0.0, -2034.0], [0.0, 43386.0, 0.0], [-2034.0, 0.0, 54233.0]],
            "initial_fluid_mass_kg": 1814.4,
            "initial_payload_mass_kg": 907.2,
            "attached": true,
            "thermal_capacity_j_k": 0.0,
            "nominal_power_w": 0.0
        }],
        "dynamics": {
            "JsbsimXml": {
                "aircraft_dir": "aircraft",
                "model_name": "generic_twin_jet",
                "entry_asset": "fdm/generic_twin_jet.xml",
                "virtual_path": "aircraft/generic_twin_jet/generic_twin_jet.xml",
                "additional_assets": [
                    ["fdm/engines/generic_turbofan.xml", "aircraft/generic_twin_jet/engines/generic_turbofan.xml"],
                    ["fdm/engines/generic_direct.xml", "aircraft/generic_twin_jet/engines/generic_direct.xml"]
                ]
            }
        },
        "devices": []
    });
    let source = MemoryPackageSource::new(manifest.to_string().into_bytes(), assets);
    Ok(LoadedSyspack::load(&source)?)
}

#[test]
fn generic_twin_turbofan_card_runs_every_jet_regime_and_fails_closed()
-> Result<(), Box<dyn std::error::Error>> {
    let card = jet_card_json();
    let package = build_generic_jet_package(&card)?;
    let report = evaluate_package(&package)?;
    let md = report.to_markdown();
    assert!(report.all_passed, "{md}");
    assert!(md.contains("## Static Thrust Runup"), "{md}");
    assert!(md.contains("## Landing Distance"), "{md}");
    assert!(md.contains("## Steady Descent Rate"), "{md}");
    assert!(report.static_thrust.is_some());
    assert_eq!(report.stalls.len(), 3);
    assert!(report.stalls[2].sim_kcas < report.stalls[0].sim_kcas);
    assert_eq!(report.climbs.len(), 2);
    assert_eq!(report.cruises.len(), 2);
    assert!(
        report
            .cruises
            .iter()
            .all(|c| c.sim_pph.is_some() && c.sim_n1_pct.is_some())
    );
    assert_eq!(report.takeoffs.len(), 1);
    assert!((report.takeoffs[0].screen_ft - 35.0).abs() < 1e-6);
    assert_eq!(report.landings.len(), 1);
    assert_eq!(report.descents.len(), 2);
    assert!(
        report.descents[1].sim_fpm > report.descents[0].sim_fpm,
        "speed brakes must increase sink rate: clean={} sb={}",
        report.descents[0].sim_fpm,
        report.descents[1].sim_fpm
    );

    // Each regime must fail closed by itself when only its target is wrong.
    assert_each_jet_regime_fails_alone(&package, &card)?;
    Ok(())
}

#[derive(Clone, Copy)]
enum Regime {
    StaticThrust,
    OeiClimb,
    Landing,
    Descent,
    CruiseFuel,
}

fn assert_only_failed(
    r: &sim_pack::CalibrationReport,
    failed: Regime,
    pph_tol: f64,
    ktas_tol: f64,
) -> Result<(), Box<dyn std::error::Error>> {
    assert!(!r.all_passed);
    let st_ok = r.static_thrust.ok_or("missing static_thrust")?.passed;
    assert_eq!(st_ok, !matches!(failed, Regime::StaticThrust));
    assert!(r.stalls.iter().all(|x| x.passed));
    assert!(r.climbs.first().ok_or("missing climb 0")?.passed);
    assert_eq!(
        r.climbs.get(1).ok_or("missing climb 1")?.passed,
        !matches!(failed, Regime::OeiClimb)
    );
    let c0 = r.cruises.first().ok_or("missing cruise 0")?;
    assert_eq!(c0.passed, !matches!(failed, Regime::CruiseFuel));
    if matches!(failed, Regime::CruiseFuel) {
        assert!(c0.residual_ktas.abs() <= ktas_tol);
        assert!(c0.residual_pph.ok_or("missing residual_pph")?.abs() > pph_tol);
    }
    assert!(r.cruises.get(1).ok_or("missing cruise 1")?.passed);
    assert!(r.takeoffs.iter().all(|x| x.passed));
    assert_eq!(
        r.landings.first().ok_or("missing landing 0")?.passed,
        !matches!(failed, Regime::Landing)
    );
    assert_eq!(
        r.descents.first().ok_or("missing descent 0")?.passed,
        !matches!(failed, Regime::Descent)
    );
    assert!(r.descents.get(1).ok_or("missing descent 1")?.passed);
    Ok(())
}

fn assert_each_jet_regime_fails_alone(
    package: &LoadedSyspack,
    card: &Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let base: CalibrationSuite = serde_json::from_value(card.clone())?;
    let pph_tol = base.tolerances.cruise_pph.ok_or("missing cruise_pph")?;
    let ktas_tol = base.tolerances.cruise_ktas;

    let mut bad = base.clone();
    let st = bad.static_thrust.as_mut().ok_or("missing static_thrust")?;
    st.min_thrust_lbf = 4200.0;
    st.max_thrust_lbf = 4600.0;
    assert_only_failed(
        &evaluate_package_against(package, &bad)?,
        Regime::StaticThrust,
        pph_tol,
        ktas_tol,
    )?;

    let mut bad = base.clone();
    bad.climb_points
        .get_mut(1)
        .ok_or("missing climb 1")?
        .target_gradient_pct = Some(15.0);
    assert_only_failed(
        &evaluate_package_against(package, &bad)?,
        Regime::OeiClimb,
        pph_tol,
        ktas_tol,
    )?;

    let mut bad = base.clone();
    bad.landing_points
        .first_mut()
        .ok_or("missing landing 0")?
        .target_total_ft = 100.0;
    assert_only_failed(
        &evaluate_package_against(package, &bad)?,
        Regime::Landing,
        pph_tol,
        ktas_tol,
    )?;

    let mut bad = base.clone();
    bad.descent_points
        .first_mut()
        .ok_or("missing descent 0")?
        .target_fpm = 5000.0;
    assert_only_failed(
        &evaluate_package_against(package, &bad)?,
        Regime::Descent,
        pph_tol,
        ktas_tol,
    )?;

    let mut bad = base;
    bad.cruise_points
        .first_mut()
        .ok_or("missing cruise 0")?
        .target_pph = Some(2000.0);
    assert_only_failed(
        &evaluate_package_against(package, &bad)?,
        Regime::CruiseFuel,
        pph_tol,
        ktas_tol,
    )?;
    Ok(())
}

#[test]
fn invalid_jet_benchmarks_are_rejected_by_validation() {
    let base: CalibrationSuite = serde_json::from_value(jet_card_json()).unwrap();
    assert!(base.validate().is_ok());

    let mut c = base.clone();
    c.static_thrust.as_mut().unwrap().min_thrust_lbf = 5000.0;
    c.static_thrust.as_mut().unwrap().max_thrust_lbf = 4000.0;
    assert!(c.validate().is_err());

    let mut c = base.clone();
    c.static_thrust.as_mut().unwrap().pressure_alt_ft = f64::NAN;
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.static_thrust.as_mut().unwrap().isa_dev_c = f64::INFINITY;
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.static_thrust.as_mut().unwrap().min_n1_pct = Some(105.0);
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.static_thrust.as_mut().unwrap().max_n1_pct = Some(125.0);
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.static_thrust.as_mut().unwrap().min_n1_pct = Some(f64::NAN);
    assert!(c.validate().is_err());

    let mut c = base.clone();
    c.landing_points[0].screen_ft = 0.0;
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.landing_points[0].flap_norm = 1.2;
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.landing_points[0].pressure_alt_ft = f64::NAN;
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.landing_points[0].isa_dev_c = 150.0;
    assert!(c.validate().is_err());

    let mut c = base.clone();
    c.descent_points[0].speed_brake_norm = 1.5;
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.descent_points[0].descent_mach = Some(1.0);
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.descent_points[0].descent_mach = Some(f64::NAN);
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.descent_points[0].isa_dev_c = f64::NAN;
    assert!(c.validate().is_err());

    let mut c = base.clone();
    c.climb_points[0].flap_norm = -0.1;
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.climb_points[0].climb_mach = Some(0.0);
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.climb_points[0].throttle_norm = Some(1.1);
    assert!(c.validate().is_err());

    let mut c = base.clone();
    c.cruise_points[0].target_pph = Some(0.0);
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.cruise_points[0].max_kcas = Some(-10.0);
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.takeoff_points[0].screen_ft = f64::NAN;
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.takeoff_points[0].engines_inoperative_after_kcas = Some(f64::INFINITY);
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.tolerances.descent_fpm = Some(0.0);
    assert!(c.validate().is_err());
    let mut c = base;
    c.stalls[0].flap_norm = 1.5;
    assert!(c.validate().is_err());
}
