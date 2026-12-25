//! The Citation Longitude package: what it declares, its published performance and its
//! two turbofans.

use jsbsim::{Fdm, LoadOptions};
use sim_core::{
    Block, ControlInputs, EngineStartMode, JSBSIM_DEFAULT_PERIOD, JsbsimFdmBlock, JsbsimFdmConfig,
    KinematicInput, SystemControls,
};
use sim_geo::Geodetic;
use sim_pack::{
    DirectoryPackageSource, LoadedSyspack, SystemKind, VariantRegistry, builtin_longitude_package,
    evaluate_package,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn the_built_in_package_is_the_one_in_the_tree_and_weighs_what_it_declares() -> TestResult {
    let package = builtin_longitude_package()?;
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vehicles/longitude");
    assert_eq!(
        package,
        LoadedSyspack::load(&DirectoryPackageSource::new(dir))?
    );
    assert_eq!(package.manifest().kind, SystemKind::FixedWing);
    let registry = VariantRegistry::builtin()?;
    let entry = registry.variant("longitude").ok_or("not registered")?;
    assert_eq!(entry.family, "citation");
    assert_eq!(entry.default_livery_id(), Some("demonstrator"));
    let pounds = package.tree().mass_properties()?.total_mass_kg / 0.453_592_37;
    assert!((pounds - 29_900.0).abs() < 0.1, "{pounds} lb");
    Ok(())
}

/// Every stall, climb, cruise and take-off on the card, within the card's tolerances.
#[test]
fn the_flight_model_meets_its_performance_card() -> TestResult {
    let report = evaluate_package(&builtin_longitude_package()?)?;
    let text = report.to_markdown();
    assert!(text.contains("(`PASS`)"), "{text}");
    assert!(!text.contains("| FAIL |"), "{text}");
    Ok(())
}

/// Both engines are counted and report a fan speed in flight.
#[test]
fn both_turbofans_run_and_report_their_fan_speed() -> TestResult {
    let package = builtin_longitude_package()?;
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_path, model) = package.jsbsim_model()?;
    let mut block = JsbsimFdmBlock::new(&JsbsimFdmConfig {
        resolver: &files,
        aircraft_path,
        model,
        period: JSBSIM_DEFAULT_PERIOD,
        initial: Geodetic::from_degrees(37.65, -97.43, 3_048.0),
        heading_rad: 0.0,
        speed_m_s: 150.0,
        alpha_rad: 0.03,
        engine_start: EngineStartMode::Running,
    })?;
    block.set_system_controls(SystemControls {
        gear_down: false,
        ..SystemControls::running_defaults()
    });
    let controls = ControlInputs {
        throttle: 0.85,
        ..ControlInputs::default()
    };
    for _ in 0..1200 {
        block.step(&KinematicInput { controls })?;
    }
    let gauges = block.articulation().gauges;
    assert_eq!(gauges.engine_count, 2, "{gauges:?}");
    for engine in gauges.engines.iter().take(2) {
        assert!((60.0..=101.0).contains(&engine.n1_pct), "{engine:?}");
    }
    Ok(())
}

/// Each lever moves its own engine and leaves the other at idle.
#[test]
fn each_thrust_lever_moves_its_own_engine() -> TestResult {
    let package = builtin_longitude_package()?;
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_dir, model) = package.jsbsim_model()?;
    for (moved, still) in [(0, 1), (1, 0)] {
        let mut fdm = Fdm::with_options(LoadOptions::new().with_strict(true))?;
        fdm.set_dt(1.0 / 120.0);
        fdm.load_model(&files, aircraft_dir, model)?;
        fdm.set_property("ic/h-sl-ft", 10_000.0)?;
        fdm.set_property("ic/vt-fps", 500.0)?;
        fdm.set_property("propulsion/set-running", -1.0)?;
        fdm.set_property(&format!("fcs/throttle-cmd-norm[{moved}]"), 1.0)?;
        fdm.set_property(&format!("fcs/throttle-cmd-norm[{still}]"), 0.0)?;
        fdm.run_ic()?;
        for _ in 0..1200 {
            fdm.run()?;
        }
        let high = fdm.get_property(&format!("propulsion/engine[{moved}]/thrust-lbs"))?;
        let idle = fdm.get_property(&format!("propulsion/engine[{still}]/thrust-lbs"))?;
        assert!(high > 5.0 * idle.max(100.0), "{high} lb against {idle} lb");
    }
    Ok(())
}
