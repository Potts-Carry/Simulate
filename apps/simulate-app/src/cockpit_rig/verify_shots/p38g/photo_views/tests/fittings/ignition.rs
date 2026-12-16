//! Centres of the outer tips, constrained independently of the circular
//! rim. The top of the master disappears behind the sill on the right.

use super::{DVec3, centre, front, points, wings};
use crate::cockpit_rig::verify_shots::p38g::photo_views::{
    front_controls, wing_cameras, wing_controls,
};
use sim_core::AirframeArticulation;

// Average the last millimetre of the blade where the highlights change
// side. Following the brightest point would shift the mark as it rotates.
fn end(verts: &[DVec3], axis: DVec3) -> DVec3 {
    let limit = verts
        .iter()
        .map(|p| p.dot(axis))
        .fold(f64::NEG_INFINITY, f64::max);
    centre(
        verts
            .iter()
            .copied()
            .filter(|p| p.dot(axis) > limit - 0.001),
    )
}

#[test]
fn both_rotary_handles_register_at_the_lower_edge_of_the_ignition_face() {
    let mut left = AirframeArticulation::default();
    wing_controls(&mut left, false);
    let mut straight = left;
    front_controls(&mut straight);
    for (key, expected, side) in [
        ("MagnetoLeft", [353.3, 388.6], [[91., 385.6], [381., 420.]]),
        (
            "MagnetoRight",
            [380.5, 388.7],
            [[115.4, 380.], [403.5, 426.5]],
        ),
    ] {
        let path = format!("/SwitchBoxes/{key}");
        let down = DVec3::new(0., -1., -0.0895).normalize();
        let toe = end(&points(&left, &path), down);
        assert!(toe.distance(end(&points(&straight, &path), down)) < 1e-6);
        wings(toe, side, 2.15);
        front(toe, expected, 1.55);
    }
}

#[test]
fn the_master_blade_is_foreshortened_in_z4986() {
    let mut state = AirframeArticulation::default();
    wing_controls(&mut state, false);
    let up = points(&state, "/SwitchBoxes/IgnitionMaster");
    let [(name, size, cam), _] = wing_cameras();
    let wing = super::project(&cam, size, end(&up, DVec3::Z));
    assert!(
        wing.distance(super::DVec2::new(85.7, 351.7)) < 2.3,
        "{name} {wing}"
    );
    front_controls(&mut state);
    let down = points(&state, "/SwitchBoxes/IgnitionMaster");
    front(end(&down, -DVec3::Y), [367.5, 369.7], 1.85);
    front(end(&down, DVec3::Y), [366.8, 360.3], 2.2);
}
