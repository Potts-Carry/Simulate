//! Which way the solid blades and the blur disc turn, against the flight model's shaft phase.

use glam::{DMat4, DVec2, DVec3, Vec3};
use sim_core::{AirframeArticulation, PropellerShaft};

use super::{PartRole, SlotCameraRole, UsdAircraftAsset};

/// Radians the shaft turns between the two poses compared.
const STEP_RAD: f64 = 0.2;

fn propeller_aircraft() -> Vec<(&'static str, UsdAircraftAsset)> {
    vec![
        ("c172", UsdAircraftAsset::embedded_c172().unwrap()),
        ("n642sp", UsdAircraftAsset::embedded_n642sp().unwrap()),
        ("c172p", UsdAircraftAsset::embedded_c172p_d_ecjb().unwrap()),
        ("fixed_wing", UsdAircraftAsset::fixed_wing_uav().unwrap()),
        ("p38g", UsdAircraftAsset::p38g().unwrap()),
        ("wp3d", UsdAircraftAsset::wp3d().unwrap()),
    ]
}

/// Every shaft at `phase_rad`, turning at `rpm` with the given sense. The flight model
/// integrates `phase += sense * rate`, so a clockwise shaft's phase grows.
fn shafts(rpm: f64, sense: f64, phase_rad: f64) -> AirframeArticulation {
    let shaft = PropellerShaft {
        rpm,
        sense,
        phase_rad,
        ..PropellerShaft::default()
    };
    AirframeArticulation {
        propeller_rpm: rpm,
        propeller_sense: sense,
        propeller_phase_rad: phase_rad,
        propeller_right: shaft,
        propeller_extra: [shaft; 2],
        ..AirframeArticulation::default()
    }
}

/// Path and pose of each solid propeller part.
fn blade_poses(asset: &UsdAircraftAsset, art: &AirframeArticulation) -> Vec<(String, DMat4)> {
    asset
        .evaluate_draws(art, SlotCameraRole::External)
        .iter()
        .map(|d| (&asset.parts()[d.part_index], d.part_to_aircraft))
        .filter(|(p, _)| {
            matches!(
                p.role,
                PartRole::PropellerBlades | PartRole::PropellerSpinner
            )
        })
        .map(|(p, m)| (p.prim_path.clone(), m))
        .collect()
}

/// Clockwise turn seen from the cockpit, looking along `+Y` with `+X` to starboard and `+Z`
/// up: the starboard blade goes down.
fn clockwise_rad(before: DMat4, after: DMat4) -> f64 {
    let starboard = (after * before.inverse()).transform_vector3(DVec3::X);
    (-starboard.z).atan2(starboard.x)
}

#[test]
fn solid_blades_turn_the_way_the_shaft_does() {
    for (name, asset) in propeller_aircraft() {
        for sense in [1.0, -1.0] {
            let before = blade_poses(&asset, &shafts(200.0, sense, 0.0));
            let after = blade_poses(&asset, &shafts(200.0, sense, sense * STEP_RAD));
            assert!(!before.is_empty(), "{name} has solid blades");
            for ((path, a), (_, b)) in before.into_iter().zip(after) {
                let turned = clockwise_rad(a, b);
                assert!(
                    (turned - sense * STEP_RAD).abs() < 1e-3,
                    "{name} {path}: sense {sense} turned {turned} clockwise"
                );
            }
        }
    }
}

/// The shader draws a blade at texture angle `prop_phase_rad`; follow that point back through
/// the disc's texture coordinates to see where on the aircraft it lies.
#[test]
fn the_blur_disc_turns_the_way_the_shaft_does() {
    for (name, asset) in propeller_aircraft() {
        for sense in [1.0, -1.0] {
            let before = shafts(1_400.0, sense, 0.0);
            let after = shafts(1_400.0, sense, sense * STEP_RAD);
            let [before, after] =
                [before, after].map(|a| asset.evaluate_draws(&a, SlotCameraRole::External));
            let discs = || before.iter().zip(&after).filter(|(d, _)| d.is_prop_disc);
            assert!(discs().next().is_some(), "{name} has a blur disc");
            for (a, b) in discs() {
                let part = &asset.parts()[a.part_index];
                let azimuth = |angle: f32| {
                    let aim = DVec2::from_angle(f64::from(angle));
                    let rim = part
                        .vertices
                        .iter()
                        .filter(|v| v.uv[0].hypot(v.uv[1]) > 0.9);
                    let toward = rim.fold(DVec3::ZERO, |sum, v| {
                        let uv = DVec2::new(f64::from(v.uv[0]), f64::from(v.uv[1]));
                        let at = Vec3::from_array(v.position).as_dvec3();
                        sum + at * uv.normalize().dot(aim)
                    });
                    let toward = a.part_to_aircraft.transform_vector3(toward);
                    (-toward.z).atan2(toward.x)
                };
                let turned = azimuth(b.prop_phase_rad) - azimuth(a.prop_phase_rad);
                let turned = turned.sin().atan2(turned.cos());
                assert!(
                    (turned - sense * STEP_RAD).abs() < 0.02,
                    "{name} {}: sense {sense} turned {turned} clockwise",
                    part.prim_path
                );
            }
        }
    }
}
