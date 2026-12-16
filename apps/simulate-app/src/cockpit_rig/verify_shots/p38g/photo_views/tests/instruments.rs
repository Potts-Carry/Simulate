//! The supporting panel and the projected instruments occupy different
//! planes. Check the exposed edges and fasteners as well as dial centres.

use super::super::Z4986_CAMERA;
use super::{DVec2, DVec3, project, wing_cameras};
use sim_p38g::{P38MeshPrim, p38g_mesh_prims};

fn centre(part: &P38MeshPrim, select: impl Fn(DVec3) -> bool) -> DVec3 {
    let mut lo = DVec3::INFINITY;
    let mut hi = DVec3::NEG_INFINITY;
    for v in &part.vertices {
        let p = DVec3::from(v.position.map(f64::from));
        if select(p) {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    let origin = lo.midpoint(hi);
    assert!(origin.is_finite(), "missing feature on {}", part.prim_path);
    part.rest_to_aircraft.transform_point3(origin)
}

fn left_front(p: DVec3, left: [f64; 2], front: [f64; 2], limit: f64) {
    let (_, size, wing) = &wing_cameras()[0];
    for (camera, size, observed) in [(wing, *size, left), (&Z4986_CAMERA, [788, 619], front)] {
        let pixel = project(camera, size, p);
        assert!(
            pixel.distance(DVec2::from(observed)) < limit,
            "{p} at {pixel}, observed {observed:?}"
        );
    }
}

#[test]
fn the_compass_stands_out_on_its_bracket_in_both_plates() {
    let parts = p38g_mesh_prims();
    let piece = |suffix: &str| {
        parts
            .iter()
            .find(|p| p.prim_path.ends_with(suffix))
            .unwrap()
    };
    let screws = piece("/Compass/Screws");
    for (side, left, front) in [
        (-1., [209.7, 175.3], [495.4, 204.4]),
        (1., [245.5, 169.5], [541.4, 204.7]),
    ] {
        let head = centre(screws, |p| {
            p.x * side > 0.028 && p.z < -0.028 && p.y.abs() < 0.002
        });
        left_front(head, left, front, 1.2);
    }
    // The plate edge, aperture and rolled lip did not set the mounting plane.
    let glass = piece("/Compass/CoverGlass");
    let lip = centre(glass, |p| p.z < -0.018);
    left_front(lip, [227.3, 164.9], [517.5, 195.5], 3.1);
    let edge = centre(screws, |p| p.z < -0.040 && p.y.abs() < 0.003);
    left_front(edge, [228.8, 178.], [518.4, 210.7], 2.);
    let bracket = piece("/Compass/Bracket");
    let chin = centre(bracket, |p| p.y < 0.0025 && p.z < -0.054);
    left_front(chin, [228.4, 185.8], [518.8, 216.8], 2.3);
}
