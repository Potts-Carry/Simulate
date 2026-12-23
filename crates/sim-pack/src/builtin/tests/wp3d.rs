use std::path::{Path, PathBuf};

use sim_core::{CAMERA_DEFAULT_PERIOD, CameraMount};

use crate::{
    CotsDevice, DirectoryPackageSource, DynamicsSpec, LoadedSyspack, SystemKind,
    builtin_wp3d_package,
};

fn wp3d_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vehicles/wp3d")
}

#[test]
fn the_builtin_wp3d_declares_liveries_sensors_and_matches_fdm_mass() {
    let package = builtin_wp3d_package().unwrap();
    assert_eq!(package.manifest().id, "wp3d");
    assert_eq!(package.manifest().kind, SystemKind::FixedWing);
    assert!(matches!(
        package.manifest().dynamics,
        DynamicsSpec::JsbsimXml { .. }
    ));
    assert_eq!(package.jsbsim_model().unwrap(), ("aircraft", "wp3d"));

    let catalog = package.livery_catalog().expect("WP-3D livery catalog");
    assert_eq!(catalog.default_livery, "n43rf");
    assert_eq!(catalog.liveries.len(), 2);
    let n43rf = catalog.default_entry().expect("default N43RF livery");
    assert_eq!(n43rf.id, "n43rf");
    assert_eq!(n43rf.serial_number, "5621");
    assert_eq!(n43rf.tail_code, "N43RF");
    assert_eq!(n43rf.tactical_number, "NOAA43");
    assert!(package.asset(&n43rf.flightgear_xml).is_some());

    let n42rf = catalog.livery("n42rf").expect("secondary N42RF livery");
    assert_eq!(n42rf.serial_number, "5620");
    assert_eq!(n42rf.tail_code, "N42RF");
    assert_eq!(n42rf.tactical_number, "NOAA42");
    assert!(package.asset(&n42rf.flightgear_xml).is_some());

    let devices = package.instantiate_cots_devices().unwrap();
    let [imu, barometer] = devices.as_slice() else {
        panic!("unexpected WP-3D COTS devices: {devices:?}");
    };
    assert!(matches!(imu.device, CotsDevice::Icm42688(_)));
    assert!(matches!(barometer.device, CotsDevice::Bmp390(_)));

    let cameras = package.camera_mounts().unwrap();
    let [camera] = cameras.as_slice() else {
        panic!("unexpected WP-3D camera mounts: {cameras:?}");
    };
    let nose = CameraMount::forward_nose(camera.mount.offset_body_m);
    assert!(
        camera
            .mount
            .body_to_camera
            .angle_between(nose.body_to_camera)
            < 1e-7
    );
    assert_eq!(camera.period, CAMERA_DEFAULT_PERIOD);
    assert!(package.pitot_static_device("pitot_static").is_some());

    let mass = package.tree().mass_properties().unwrap();
    let pounds = mass.total_mass_kg / 0.453_592_37;
    assert!((pounds - 115_000.0).abs() < 0.05, "{pounds}");
}

#[test]
fn embedded_and_in_tree_wp3d_packages_are_identical() {
    let embedded = builtin_wp3d_package().unwrap();
    let in_tree = LoadedSyspack::load(&DirectoryPackageSource::new(wp3d_dir())).unwrap();
    assert_eq!(embedded, in_tree);
    assert_eq!(
        embedded.tree().mass_properties().unwrap(),
        in_tree.tree().mass_properties().unwrap()
    );
}
