//! Measure actual drawn vertices in the model frame, including blade phase.
use crate::{SlotCameraRole, UsdAircraftAsset, UsdMeshPart};
use glam::{DMat4, DVec3};
use sim_core::{AirframeArticulation, PropellerShaft};

fn pose<'a>(
    asset: &'a UsdAircraftAsset,
    art: &AirframeArticulation,
    path: &str,
) -> (&'a UsdMeshPart, DMat4) {
    asset
        .evaluate_draws(art, SlotCameraRole::External)
        .into_iter()
        .find_map(|d| {
            let p = asset.parts().get(d.part_index)?;
            (p.prim_path == path).then_some((p, d.part_to_aircraft))
        })
        .unwrap_or_else(|| panic!("No draw for {path}"))
}

#[test]
fn six_pitch_shafts_hold_station_through_spin_and_feather() {
    use sim_p38g::{BOOM_X, PROP_BLADE_OFFSET_M, PROP_HUB_Y, PROP_HUB_Z, PROP_RADIUS_M};
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    for (left, right) in [(16.8, 87.0), (34.0, 51.8), (87.0, 16.8)] {
        let art = AirframeArticulation {
            propeller_phase_rad: -0.76,
            propeller_sense: -1.0,
            propeller_blade_angle_deg: left,
            propeller_right: PropellerShaft {
                rpm: 0.0,
                phase_rad: 1.22,
                sense: 1.0,
                blade_angle_deg: right,
            },
            ..Default::default()
        };
        for (side, sign, angle, phase) in [("Left", -1.0, left, -0.76), ("Right", 1.0, right, 1.22)]
        {
            let hub = DVec3::new(
                sign * f64::from(BOOM_X),
                f64::from(PROP_HUB_Y + PROP_BLADE_OFFSET_M),
                f64::from(PROP_HUB_Z),
            );
            for i in 0..3 {
                let path = format!("/P38g/Prop{side}/Blade{i}");
                let (blade, m) = pose(&asset, &art, &path);
                let (_, tip) = pose(&asset, &art, &format!("/P38g/Prop{side}/BladeTip{i}"));
                assert_eq!(m, tip);
                let spin = phase + f64::from(i) * std::f64::consts::TAU / 3.0;
                let radial = DMat4::from_rotation_y(spin).transform_vector3(DVec3::X);
                assert!(m.transform_point3(DVec3::ZERO).distance(hub) < 1e-6);
                assert!(m.transform_vector3(DVec3::X).distance(radial) < 1e-6);
                let tangent = sign * DVec3::Y.cross(radial);
                let mut section = blade
                    .vertices
                    .iter()
                    .map(|v| glam::Vec3::from(v.position).as_dvec3())
                    .filter(|p| (p.x - 0.75 * f64::from(PROP_RADIUS_M)).abs() < 1e-5);
                let chord = m.transform_vector3(section.next().unwrap() - section.nth(23).unwrap());
                let beta = chord.y.atan2(chord.dot(tangent)).to_degrees();
                assert!((beta - angle).abs() < 0.01, "{path} {beta} vs {angle}");
            }
        }
    }
}

#[test]
fn single_engine_blur_is_on_the_spinning_side() {
    let aircraft = UsdAircraftAsset::p38g_shared().unwrap();
    let art = AirframeArticulation {
        propeller_feathered: [true, false],
        propeller_blade_angle_deg: 87.0,
        propeller_right: PropellerShaft {
            phase_rad: 0.5,
            rpm: 1400.0,
            sense: 1.0,
            blade_angle_deg: 37.0,
        },
        ..Default::default()
    };
    let draws = aircraft.evaluate_draws(&art, SlotCameraRole::External);
    let mut discs = draws.iter().filter(|d| d.is_prop_disc);
    let d = discs.next().unwrap();
    assert_eq!(
        aircraft.parts()[d.part_index].prim_path,
        "/P38g/PropDiscRight"
    );
    assert!(discs.next().is_none());
    assert!((d.prop_phase_rad + 0.5 - std::f32::consts::TAU).abs() < 1e-5);
    assert!((d.blade_pitch_rad.to_degrees() - 37.0).abs() < 0.001);
}
