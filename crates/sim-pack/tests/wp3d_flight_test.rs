//! Built-in package, 4-engine Allison T56-A-14 turboprop flight dynamics,
//! feathering, and calibration verification for `vehicles/wp3d` (NOAA WP-3D Orion).

use jsbsim::{Fdm, LoadOptions};
use sim_core::{
    Block, ControlInputs, EngineStartMode, JSBSIM_DEFAULT_PERIOD, JsbsimFdmBlock, JsbsimFdmConfig,
    KinematicInput, SystemControls,
};
use sim_geo::Geodetic;
use sim_pack::{MeshFeature, SystemKind, VariantRegistry, builtin_wp3d_package, evaluate_package};

fn load_strict_fdm() -> Result<Fdm, Box<dyn std::error::Error>> {
    let package = builtin_wp3d_package()?;
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_dir, model_name) = package.jsbsim_model()?;
    let mut fdm = Fdm::with_options(LoadOptions::new().with_strict(true))?;
    fdm.set_dt(1.0 / 120.0);
    fdm.load_model(&files, aircraft_dir, model_name)?;
    Ok(fdm)
}

#[test]
fn wp3d_builtin_package_verifies_mass_liveries_landmarks_and_views()
-> Result<(), Box<dyn std::error::Error>> {
    let package = builtin_wp3d_package()?;
    assert_eq!(package.manifest().id, "wp3d");
    assert_eq!(package.manifest().kind, SystemKind::FixedWing);
    assert_eq!(package.jsbsim_model()?, ("aircraft", "wp3d"));

    let registry = VariantRegistry::builtin()?;
    let desc = registry.variant("wp3d").expect("wp3d in VariantRegistry");
    assert_eq!(desc.family, "p3");
    assert_eq!(desc.family_name, "Lockheed P-3 / WP-3D Orion");

    let catalog = package.livery_catalog().expect("WP-3D livery catalog");
    assert_eq!(catalog.default_livery, "n43rf");
    assert_eq!(catalog.liveries.len(), 2);
    assert!(catalog.livery("n43rf").is_some());
    assert!(catalog.livery("n42rf").is_some());

    let landmarks = package
        .structural_landmarks()
        .expect("WP-3D structural landmarks");
    assert!(matches!(
        &landmarks.height.feature,
        MeshFeature::PrimBoxCentre { prim_path } if prim_path == "/Wp3d/PropDisc2"
    ));

    let views = package.camera_view_set();
    assert!(views.views.len() >= 20, "expected >= 20 WP-3D camera views");

    let mass = package.tree().mass_properties()?;
    let manifest_lbs = mass.total_mass_kg / 0.453_592_37;
    let mut fdm = load_strict_fdm()?;
    fdm.run_ic()?;
    let jsbsim_lbs = fdm.get_property("inertia/weight-lbs")?;
    assert!(
        (manifest_lbs - jsbsim_lbs).abs() < 0.05,
        "manifest {manifest_lbs:.2} lb vs jsbsim {jsbsim_lbs:.2} lb"
    );
    Ok(())
}

fn spawn_airborne_wp3d() -> Result<JsbsimFdmBlock, Box<dyn std::error::Error>> {
    let package = builtin_wp3d_package()?;
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_path, model) = package.jsbsim_model()?;
    Ok(JsbsimFdmBlock::new(&JsbsimFdmConfig {
        resolver: &files,
        aircraft_path,
        model,
        period: JSBSIM_DEFAULT_PERIOD,
        initial: Geodetic::from_degrees(27.9889, -82.0186, 3_048.0),
        heading_rad: 0.0,
        speed_m_s: 120.0,
        alpha_rad: 0.03,
        engine_start: EngineStartMode::Running,
    })?)
}

#[test]
fn wp3d_four_turboprops_run_produce_thrust_and_feather_independently()
-> Result<(), Box<dyn std::error::Error>> {
    let mut block = spawn_airborne_wp3d()?;
    block.set_system_controls(SystemControls {
        gear_down: false,
        flaps_norm: 0.45,
        ..SystemControls::running_defaults()
    });
    let mut controls = ControlInputs {
        throttle: 0.85,
        ..ControlInputs::default()
    };
    for _ in 0..360 {
        let rate = block.output().angular_rate_body;
        controls.roll = (-0.8 * rate.x).clamp(-1.0, 1.0);
        controls.pitch = (-0.6 * rate.y).clamp(-1.0, 1.0);
        controls.yaw = (0.5 * rate.z).clamp(-1.0, 1.0);
        block.step(&KinematicInput { controls })?;
    }
    let art = block.articulation();
    assert!(block.engine_status().running);
    assert!(
        art.propeller_thrust_n > 20_000.0,
        "expected strong 4-engine thrust, got {} N",
        art.propeller_thrust_n
    );
    assert!(
        (art.flap_deg - 18.0).abs() < 0.1,
        "takeoff flap detent must be 18 deg, got {}",
        art.flap_deg
    );
    for idx in 0..4 {
        let shaft = art.propeller_shaft(idx);
        let readout = art.gauges.engines[idx];
        assert!(shaft.rpm > 850.0, "engine {idx} prop rpm {}", shaft.rpm);
        assert!(shaft.sense > 0.0, "engine {idx} sense {}", shaft.sense);
        assert!(
            readout.power_hp > 1_000.0,
            "engine {idx} hp {}",
            readout.power_hp
        );
        assert!(
            readout.itt_deg_c > 500.0,
            "engine {idx} itt {}",
            readout.itt_deg_c
        );
    }

    assert_eq!(art.gauges.engine_count, 4);
    assert!((art.gauges.fuel_lb_per_gal - 6.7).abs() < 1e-9);
    assert!(art.gauges.fuel_tanks_lbs.iter().all(Option::is_some));

    block.set_system_controls(SystemControls {
        gear_down: false,
        prop_feather_extra: [true, false],
        ..SystemControls::running_defaults()
    });
    for _ in 0..540 {
        block.step(&KinematicInput { controls })?;
    }
    let feathered = block.articulation();
    assert!(
        feathered.propeller_is_feathered(2)
            && !feathered.propeller_is_feathered(0)
            && !feathered.propeller_is_feathered(3),
        "expected only engine #3 (index 2) feathered: {:?}",
        (
            feathered.propeller_feathered,
            feathered.propeller_feathered_extra
        )
    );
    Ok(())
}

#[test]
fn wp3d_calibration_suite_runs_cleanly_within_tolerances() -> Result<(), Box<dyn std::error::Error>>
{
    let package = builtin_wp3d_package()?;
    let report = evaluate_package(&package)?;
    assert!(
        report.all_passed,
        "WP-3D failed its benchmark card:\n{}",
        report.to_markdown()
    );
    Ok(())
}
