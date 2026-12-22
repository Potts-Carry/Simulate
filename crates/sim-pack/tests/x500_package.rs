//! Verification tests for the built-in Holybro X500 V2 system package.

use sim_pack::{CotsDevice, DynamicsSpec, SystemKind, VariantRegistry, builtin_x500_package};

#[test]
fn builtin_x500_loads_with_sourced_mass_devices_and_cameras() {
    let pkg = builtin_x500_package().expect("builtin x500 package must load and verify");
    let manifest = pkg.manifest();
    assert_eq!(manifest.id, "x500");
    assert_eq!(manifest.kind, SystemKind::Multirotor);
    assert!(manifest.controls.has_gimbal);
    assert!(matches!(
        manifest.dynamics,
        DynamicsSpec::MultibodyComposed { .. }
    ));

    let mass = pkg.tree().mass_properties().expect("mass properties");
    assert!(
        (mass.total_mass_kg - 2.064).abs() < 1e-6,
        "expected 2.064 kg matching Aviate X500 FC (20.25 N), got {}",
        mass.total_mass_kg
    );

    let aero = pkg.build_aero_elements().expect("build aero elements");
    assert_eq!(aero.len(), 4, "expected 4 RotorBem aero elements");

    let cots = pkg.instantiate_cots_devices().expect("cots devices");
    assert!(
        cots.iter()
            .any(|d| matches!(d.device, CotsDevice::Icm42688(_)))
    );
    assert!(
        cots.iter()
            .any(|d| matches!(d.device, CotsDevice::Bmp390(_)))
    );
    let device_ids: Vec<&str> = manifest.devices.iter().map(|d| d.id.as_str()).collect();
    for id in ["imu", "barometer", "gps", "magnetometer", "gimbal_camera"] {
        assert!(device_ids.contains(&id), "missing device {id:?}");
    }

    let cams = pkg.camera_mounts().expect("camera mounts");
    assert_eq!(cams.len(), 1);
    assert_eq!(cams.first().map(|c| c.id.as_str()), Some("gimbal_camera"));

    let views = pkg.camera_view_set();
    let view_ids: Vec<&str> = views.views.iter().map(|v| v.id.as_str()).collect();
    for id in ["chase", "fpv_nose", "gimbal", "spotter"] {
        assert!(view_ids.contains(&id), "missing camera view {id:?}");
    }

    let registry = VariantRegistry::builtin().expect("variant registry");
    assert_eq!(
        registry.variant("x500").map(|v| v.id.as_str()),
        Some("x500")
    );
}
