use glam::{DVec3, Vec2};
use sim_core::{AirframeArticulation, InstrumentNeedles};

use super::atlas::AtlasBuilder;
use super::needle::ear_clip;
use super::{FACE_PX, face_geometry};
use crate::{PartRole, PartSurface, SlotCameraRole, UsdAircraftAsset, UsdMeshPart};

fn area([a, b, c]: [Vec2; 3]) -> f32 {
    0.5 * (b - a).perp_dot(c - a)
}

#[test]
fn ear_clipping_covers_a_concave_pointer_exactly() {
    // The altimeter's ten-thousands pointer: a triangle on a thin shaft.
    let outline = [
        Vec2::new(0.0, 10.0),
        Vec2::new(2.0, 8.0),
        Vec2::new(0.3, 8.0),
        Vec2::new(0.3, 0.0),
        Vec2::new(-0.3, 0.0),
        Vec2::new(-0.3, 8.0),
        Vec2::new(-2.0, 8.0),
    ];
    let triangles = ear_clip(&outline);
    assert_eq!(triangles.len(), outline.len() - 2);
    let total: f32 = triangles.iter().map(|&t| area(t)).sum();
    // Shaft 0.6 x 8 plus a triangle 4 wide and 2 tall.
    assert!((total - (0.6 * 8.0 + 4.0)).abs() < 1e-4, "{total}");
    assert!(triangles.iter().all(|&t| area(t) > 0.0));
}

#[test]
fn the_atlas_carries_a_full_mip_chain() {
    let mut builder = AtlasBuilder::new(5, 8);
    let rect = builder.place(4, &[255; 8 * 8 * 4]);
    assert_eq!(rect, [0.0, 0.5, 0.25, 0.5]);
    let atlas = builder.finish();
    assert_eq!(atlas.size(), (32, 16));
    let levels = atlas.levels();
    assert_eq!(levels.len(), 6);
    assert_eq!(levels.last().unwrap().len(), 4);
}

fn p38() -> UsdAircraftAsset {
    UsdAircraftAsset::p38g().unwrap()
}

fn needles(asset: &UsdAircraftAsset) -> Vec<(usize, &UsdMeshPart)> {
    asset
        .parts()
        .iter()
        .enumerate()
        .filter(|(_, p)| p.role == PartRole::InstrumentNeedle)
        .collect()
}

#[test]
fn every_p38_face_prints_its_dial_and_carries_its_needles() {
    let asset = p38();
    assert!(asset.display_atlas().is_some());
    let faces: Vec<&UsdMeshPart> = asset
        .parts()
        .iter()
        .filter(|p| p.role == PartRole::DisplaySurface)
        .collect();
    // Sixteen pack dials and eleven empty cases.
    assert_eq!(faces.len(), 27);
    let printed: Vec<_> = faces
        .iter()
        .filter(|f| !f.prim_path.ends_with("/empty"))
        .collect();
    assert_eq!(printed.len(), 16);
    for face in printed {
        let PartSurface::Display { uv_rect, glow_rgb } = face.surface else {
            panic!("{} is not printed", face.prim_path);
        };
        assert!(uv_rect[2] > 0.0 && uv_rect[3] > 0.0);
        assert!(glow_rgb.iter().any(|c| *c > 0.1), "radium paint glows");
        // The quad spans the printed face: its share of the bake's cell is
        // the face's share of the case.
        let (_, radius_m) = face_geometry(face).unwrap();
        let cell = 1.0 / 4.0;
        let share = uv_rect[2] / cell;
        let case_m = radius_m / share * 2.0;
        assert!(
            [0.079_375, 0.057_15, 0.076, 0.056]
                .iter()
                .any(|case| (case_m - case).abs() < 2e-4),
            "{} case {case_m}",
            face.prim_path
        );
    }
    // One needle per single-pointer dial, three on the altimeter and on each
    // engine gage unit, two on each fuel gauge.
    let needles = needles(&asset);
    assert_eq!(needles.len(), 11 + 3 + 2 * 3 + 2 * 2);
    let altimeter: Vec<_> = needles
        .iter()
        .filter(|(_, p)| p.prim_path.contains("/flight_altimeter/altimeter/"))
        .map(|(_, p)| p.needle_channel)
        .collect();
    let expected: Vec<_> = (0..3)
        .map(|hand| InstrumentNeedles::channel(1, hand))
        .collect();
    assert_eq!(altimeter, expected);
    assert_eq!(FACE_PX % 4, 0);
}

#[test]
fn p38_needles_stand_between_face_and_glass_and_turn_clockwise_from_the_seat() {
    let asset = p38();
    let (index, needle) = needles(&asset)
        .into_iter()
        .find(|(_, p)| p.prim_path.ends_with("/flight_airspeed/airspeed/Pointer0"))
        .unwrap();
    let face = asset
        .parts()
        .iter()
        .find(|p| p.prim_path == "/P38g/CockpitInterior/Instruments/flight_airspeed/airspeed")
        .unwrap();
    let (centre, _) = face_geometry(face).unwrap();
    let face_at = face.rest_to_aircraft.transform_point3(centre.as_dvec3());
    let pivot = needle.rest_to_aircraft.transform_point3(DVec3::ZERO);
    let out_of_face = face.rest_to_aircraft.transform_vector3(DVec3::NEG_Y);
    let standoff = (pivot - face_at).dot(out_of_face);
    assert!(
        standoff > 0.001 && standoff < 0.003,
        "{standoff} m off the face"
    );

    let tip_at = |angle: f64| {
        let mut art = AirframeArticulation::default();
        art.instrument_needles.set(0, 0, angle);
        let draws = asset.evaluate_draws(&art, SlotCameraRole::PilotEye);
        let draw = draws.iter().find(|d| d.part_index == index).unwrap();
        draw.part_to_aircraft.transform_vector3(DVec3::Z)
    };
    let (rest, quarter) = (tip_at(0.0), tip_at(std::f64::consts::FRAC_PI_2));
    assert!(rest.dot(quarter).abs() < 1e-6, "{rest} {quarter}");
    // Seen from the seat, looking into the panel, a positive angle turns
    // the needle clockwise.
    let into_panel = face.rest_to_aircraft.transform_vector3(DVec3::Y);
    assert!(
        rest.cross(quarter).dot(into_panel) > 0.9,
        "{rest} {quarter}"
    );

    let mut hidden = AirframeArticulation::default();
    hidden.instrument_needles.set_visible(0, 0, false);
    let draws = asset.evaluate_draws(&hidden, SlotCameraRole::PilotEye);
    assert!(draws.iter().all(|d| d.part_index != index));
}
