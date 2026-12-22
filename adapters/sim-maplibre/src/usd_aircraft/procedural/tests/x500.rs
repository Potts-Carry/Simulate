//! Articulation, counter-rotation, and 3-axis gimbal kinematics tests for the
//! Holybro X500 V2 OpenUSD stage loaded by `sim-maplibre`.

use glam::{DVec3, Vec3};
use sim_core::AirframeArticulation;

use crate::{SlotCameraRole, UsdAircraftAsset};

use super::blade_tip_azimuth;

#[test]
fn adjacent_quadrotor_rotors_counter_rotate() {
    let x500 = UsdAircraftAsset::x500_quadrotor().unwrap();
    let turn = |name: &str| {
        let path = format!("/X500/Rotors/{name}/Blades");
        let delta = blade_tip_azimuth(&x500, &path, 0.5) - blade_tip_azimuth(&x500, &path, 0.0);
        (delta + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
    };
    let rotor0_fr = turn("Rotor0");
    let rotor1_rl = turn("Rotor1");
    let rotor2_fl = turn("Rotor2");
    let rotor3_rr = turn("Rotor3");
    assert!((rotor0_fr - 0.5).abs() < 1e-6, "Rotor0 (CCW): {rotor0_fr}");
    assert!((rotor1_rl - 0.5).abs() < 1e-6, "Rotor1 (CCW): {rotor1_rl}");
    assert!((rotor2_fl + 0.5).abs() < 1e-6, "Rotor2 (CW): {rotor2_fl}");
    assert!((rotor3_rr + 0.5).abs() < 1e-6, "Rotor3 (CW): {rotor3_rr}");
}

#[test]
fn x500_three_axis_gimbal_articulates_in_right_hand_order() {
    let x500 = UsdAircraftAsset::x500_quadrotor().unwrap();
    let find = |suffix: &str| {
        x500.parts()
            .iter()
            .position(|p| p.prim_path.ends_with(suffix))
            .unwrap()
    };
    let lens_idx = find("/Pitch/EoGlassLens");
    let base_idx = find("/Base/RailPlate");
    let yaw_idx = find("/Yaw/MotorAndArm");
    let roll_idx = find("/Roll/UYoke");
    let sample = |art: &AirframeArticulation, idx: usize| {
        let draws = x500.evaluate_draws(art, SlotCameraRole::External);
        let d = draws.iter().find(|d| d.part_index == idx).unwrap();
        let p = &x500.parts()[idx];
        let pt = Vec3::from_array(p.vertices[0].position).as_dvec3();
        d.part_to_aircraft.transform_point3(pt)
    };
    let rest = AirframeArticulation::default();
    let (rest_lens, rest_base, rest_yaw, rest_roll) = (
        sample(&rest, lens_idx),
        sample(&rest, base_idx),
        sample(&rest, yaw_idx),
        sample(&rest, roll_idx),
    );

    // Pan right (+0.6 rad): Base stationary, Yaw/Roll/Pitch move right (+X).
    let pan = AirframeArticulation {
        gimbal_pan_rad: 0.6,
        ..rest
    };
    assert!((sample(&pan, base_idx) - rest_base).length() < 1e-6);
    assert!(sample(&pan, yaw_idx).distance(rest_yaw) > 0.004);
    assert!(sample(&pan, lens_idx).x > rest_lens.x + 0.01);

    // Tilt up (+0.5 rad): Yaw and Roll stay fixed; Pitch lens moves upward (+Z).
    let tilt = AirframeArticulation {
        gimbal_tilt_rad: 0.5,
        ..rest
    };
    assert!((sample(&tilt, yaw_idx) - rest_yaw).length() < 1e-6);
    assert!((sample(&tilt, roll_idx) - rest_roll).length() < 1e-6);
    assert!(sample(&tilt, lens_idx).z > rest_lens.z + 0.01);

    // Roll right-wing down (+0.5 rad): Yaw stays fixed; Roll yoke rotates.
    let roll = AirframeArticulation {
        gimbal_roll_rad: 0.5,
        ..rest
    };
    assert!((sample(&roll, yaw_idx) - rest_yaw).length() < 1e-6);
    assert!(sample(&roll, roll_idx).distance(rest_roll) > 0.005);
    let _ = DVec3::ZERO;
}

#[test]
#[ignore = "rewrites compact builtin/data/x500.ao"]
fn regenerate_x500_occlusion_table() {
    let asset = super::super::x500_quadrotor_unskinned(false).unwrap();
    let table = crate::usd_aircraft::occlusion::baked_table_compact(asset.parts());
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/usd_aircraft/builtin/data/x500.ao");
    std::fs::write(path, table).unwrap();
}
