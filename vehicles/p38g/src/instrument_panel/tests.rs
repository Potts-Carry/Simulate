use glam::{DVec3, Vec3};

use super::{
    BEZEL_PROUD_M, DIAL_FRACTION, FACE_RECESS_M, GLASS_RECESS_M, instrument_panel_prims, openings,
};
use crate::{P38PartRole, p38g_cockpit_contract};

#[test]
fn every_layout_slot_gets_one_display_surface_sized_from_its_bezel() {
    let openings = openings();
    assert_eq!(openings.len(), 7, "usaaf-1943-fighter has seven slots");
    let prims = instrument_panel_prims();
    let faces: Vec<_> = prims
        .iter()
        .filter(|p| p.role == P38PartRole::DisplaySurface)
        .collect();
    assert_eq!(faces.len(), openings.len());
    for o in &openings {
        let path = format!(
            "/P38g/CockpitInterior/Instruments/{}/{}",
            o.slot, o.instrument
        );
        let face = faces.iter().find(|p| p.prim_path == path).expect(&path);
        let xs: Vec<f32> = face.vertices.iter().map(|v| v.position[0]).collect();
        let width = xs.iter().copied().fold(f32::MIN, f32::max)
            - xs.iter().copied().fold(f32::MAX, f32::min);
        assert!((width - o.dial_diameter_m).abs() < 1e-5);
        // The pack prints the face at the bezel bore's share of the case.
        assert!((o.dial_diameter_m - o.case_diameter_m * DIAL_FRACTION).abs() < 5e-4);
        // u runs right, v runs down the dial.
        let top_left = face.vertices.iter().find(|v| v.uv == [0.0, 0.0]).unwrap();
        let bottom_right = face.vertices.iter().find(|v| v.uv == [1.0, 1.0]).unwrap();
        assert!(top_left.position[0] < bottom_right.position[0]);
        assert!(top_left.position[2] > bottom_right.position[2]);
    }
}

#[test]
fn dial_faces_face_the_pilot_recessed_behind_bezel_and_glass() {
    const {
        assert!(GLASS_RECESS_M < FACE_RECESS_M);
        assert!(FACE_RECESS_M >= 0.008 && FACE_RECESS_M <= 0.010);
        assert!(
            BEZEL_PROUD_M > GLASS_RECESS_M,
            "glass sits inside the bezel"
        );
    }
    let eye = DVec3::from_array(p38g_cockpit_contract().design_eyepoint_m.map(f64::from));
    for prim in instrument_panel_prims()
        .iter()
        .filter(|p| p.role == P38PartRole::DisplaySurface)
    {
        let at = |i: usize| {
            let p = Vec3::from_array(prim.vertices[i].position).as_dvec3();
            prim.rest_to_aircraft.transform_point3(p)
        };
        let [a, b, c] = [0, 1, 2].map(|k| at(prim.indices[k] as usize));
        let normal = (b - a).cross(c - a).normalize();
        assert!(
            normal.dot((eye - a).normalize()) > 0.5,
            "{}",
            prim.prim_path
        );
    }
}
