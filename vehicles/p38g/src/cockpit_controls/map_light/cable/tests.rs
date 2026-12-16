//! The hanging spans have different joint chains. Check the
//! mesh at the shared centres and follow the chains in order.

use glam::{Mat4, Vec3};

use super::{DROP, ELBOW, END, TURN};
use crate::cockpit_controls::map_light::{MOUTH, prims};
use crate::mesh::P38MeshPrim;

fn pose(part: &P38MeshPrim, at: f32) -> Mat4 {
    part.control_joints
        .iter()
        .fold(part.rest_to_aircraft.as_mat4(), |m, j| {
            assert!(!j.slides);
            let p = Vec3::from(j.origin_m);
            let rot = Mat4::from_axis_angle(Vec3::from(j.axis), j.per_unit * (at - j.rest));
            m * Mat4::from_translation(p) * rot * Mat4::from_translation(-p)
        })
}

#[test]
fn the_socket_cord_bend_and_fixed_eye_stay_connected() {
    let parts = prims();
    let get = |name: &str| parts.iter().find(|p| p.prim_path.ends_with(name)).unwrap();
    let tail = END - (MOUTH - END).normalize() * 0.012;
    let eye = super::eye();
    for (a, b, p) in [
        (get("/Gland"), get("/Cable"), tail),
        (get("/Cable"), get("/Return"), tail + ELBOW),
        (get("/Return"), get("/Tail"), tail + TURN),
        (get("/Tail"), get("/Loop"), tail + DROP),
        (get("/Loop"), get("/Clamp"), eye),
    ] {
        for part in [a, b] {
            let near = part
                .vertices
                .iter()
                .filter(|v| Vec3::from(v.position).distance(p) < 0.0051);
            assert!(
                near.count() >= 12,
                "missing attachment on {}",
                part.prim_path
            );
        }
        for k in 0..=128 {
            let q = k as f32 / 128.;
            let r = pose(a, q).transform_point3(p);
            let s = pose(b, q).transform_point3(p);
            assert!(s.distance(r) < 0.00001, "split at {p} with lamp at {q}");
        }
    }
}

fn knob_sweep(knob: &P38MeshPrim) -> (f32, Vec<Vec3>) {
    let pts = || knob.vertices.iter().map(|v| Vec3::from(v.position));
    let low = pts().fold(Vec3::splat(f32::INFINITY), Vec3::min);
    let high = pts().fold(Vec3::splat(f32::NEG_INFINITY), Vec3::max);
    let centre = low.midpoint(high);
    let radius = pts().map(|v| v.distance(centre)).fold(0_f32, f32::max);
    let arc = (0..=48)
        .map(|i| pose(knob, i as f32 / 48.).transform_point3(centre))
        .collect();
    (radius, arc)
}

#[test]
fn the_cord_misses_the_quadrant_knobs_through_independent_travel() {
    let knobs: Vec<_> = crate::cockpit_controls::cockpit_control_prims()
        .iter()
        .filter(|p| p.prim_path.contains("/EngineQuadrant/") && p.prim_path.ends_with("/Knob"))
        .map(knob_sweep)
        .collect();
    assert_eq!(knobs.len(), 6);
    let lamp = prims();
    for suffix in ["/Cable", "/Return", "/Tail", "/Loop"] {
        let part = lamp.iter().find(|p| p.prim_path.ends_with(suffix)).unwrap();
        for k in 0..=48 {
            let frame = pose(part, k as f32 / 48.);
            for v in &part.vertices {
                let p = frame.transform_point3(Vec3::from(v.position));
                for (radius, arc) in &knobs {
                    let limit = (radius + 0.0006).powi(2);
                    assert!(
                        arc.iter().all(|c| c.distance_squared(p) > limit),
                        "{suffix} at {k}, point {p}"
                    );
                }
            }
        }
    }
}
