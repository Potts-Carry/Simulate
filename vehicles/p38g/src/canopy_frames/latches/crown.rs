//! The same grip is seen edge-on in Z-4986 and from above in
//! 01-75FB-1 figure 23. Those rays constrain the triangular loop and
//! the bends that carry it over the padded rail. Joint sections and
//! the small fittings behind the pin heads are estimates.

use std::f32::consts::TAU;

use glam::Vec3;

use super::{Hardware, bow_section};
use crate::mesh::{Inside, MeshBuilder, fair_curve};

pub(super) fn arms(h: &mut Hardware, y: f32, side: f32) {
    let (p, t, n) = bow_section(y, side * 0.321);
    let anchor = p + n * 0.018 - Vec3::Y * 0.012;
    let hinge = Vec3::new(side * 0.099, y - 0.021, 0.908);
    h.cast
        .casting(anchor, t * 0.027, n * 0.013, Vec3::Y * 0.008, 0.006);
    let end = Vec3::new(side * 0.065, y - 0.026, 0.900);
    let arm = (end - hinge) * 0.5;
    h.alloy.casting(
        hinge + arm,
        arm,
        arm.cross(Vec3::Y).normalize_or(Vec3::Z) * 0.0072,
        Vec3::Y * 0.005,
        0.005,
    );
    h.steel.revolve(
        hinge,
        Vec3::NEG_Y,
        &[
            [-0.011, 0.],
            [-0.011, 0.0098],
            [-0.009, 0.0106],
            [0.006, 0.0106],
            [0.007, 0.0101],
            [0.0075, 0.0082],
            [0.010, 0.0082],
            [0.011, 0.0064],
            [0.011, 0.],
        ],
        32,
    );
    h.alloy
        .screw(hinge - Vec3::Y * 0.011, Vec3::NEG_Y, 0.0078, side * 0.4);
    let link = [
        end - Vec3::X * side * 0.001,
        Vec3::new(side * 0.060, 0.311, 0.902),
        Vec3::new(side * 0.055, 0.294, 0.911),
        Vec3::new(side * 0.042, 0.277, 0.9185),
        Vec3::new(side * 0.026, 0.267, 0.9235),
        Vec3::new(side * 0.010, 0.261, 0.9275),
        Vec3::new(side * 0.003, 0.255, 0.929),
    ];
    h.alloy.conduit(&fair_curve(&link, 5), 0.0046, 18);
    let line = [
        anchor,
        anchor + t * side * 0.024,
        Vec3::new(side * 0.161, y - 0.023, 0.875),
    ];
    h.steel.conduit(&fair_curve(&line, 4), 0.003, 10);
}

// The tangent plane at the middle of the straight grip coincides on
// both sides. Carry its first section round once to close without caps.
pub(super) fn loop_grip() -> MeshBuilder {
    let mut grip = MeshBuilder::new();
    let centre = Vec3::new(0., 0.211, 0.9313);
    let pole = Vec3::new(0., 0.254, 0.929);
    let wing = |sign: f32| {
        [
            Vec3::new(sign * 0.0425, 0.211, 0.9313),
            Vec3::new(sign * 0.0525, 0.213, 0.931),
            Vec3::new(sign * 0.058, 0.218, 0.9313),
            Vec3::new(sign * 0.0595, 0.224, 0.9318),
            Vec3::new(sign * 0.057, 0.2305, 0.932),
            Vec3::new(sign * 0.049, 0.235, 0.9317),
            Vec3::new(sign * 0.024, 0.247, 0.930),
            Vec3::new(sign * 0.009, 0.2525, 0.9293),
        ]
    };
    let mut path = vec![centre];
    path.extend(wing(1.));
    path.push(pole);
    path.extend(wing(-1.).into_iter().rev());
    path.push(centre);
    let pts = fair_curve(&path, 5);
    let mut rings = Vec::new();
    for (i, &p) in pts.iter().enumerate() {
        let a = pts.get(i.saturating_sub(1)).copied().unwrap_or(centre);
        let b = pts.get(i.wrapping_add(1)).copied().unwrap_or(centre);
        let axis = if p == centre {
            Vec3::X
        } else {
            (b - a).normalize_or(Vec3::X)
        };
        let out = axis.cross(Vec3::Z).normalize_or(Vec3::Y);
        let up = out.cross(axis);
        rings.push(
            (0..20)
                .map(|j| {
                    let (s, c) = (TAU * j as f32 / 20.).sin_cos();
                    p + (out * c + up * s) * 0.0046
                })
                .collect(),
        );
    }
    grip.loft(&rings, false, Inside::Axis);
    grip
}
