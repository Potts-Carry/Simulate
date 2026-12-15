//! Angular bracket below the quadrant, inclined toward the seated pilot.
//! Only the legible scale divisions and windows are present. The meter
//! has no pressure or flow source in the simulation.

use super::{Housing, Vec3, X, Y, Z};
use crate::mesh::fair_curve;

pub(super) fn indicator(h: &mut Housing) {
    let centre = Vec3::new(-0.246, 0.395, -0.020);
    let n = Vec3::new(0.71, -0.27, 0.65).normalize();
    let u = Vec3::new(-n.y, n.x, 0.).normalize();
    let v = n.cross(u);
    let face = centre - v * 0.018;
    let back = face - n * 0.048;
    h.shell
        .casting(face - n * 0.026, u * 0.042, v * 0.057, n * 0.022, 0.004);
    h.plated
        .casting(face - n * 0.003, u * 0.043, v * 0.058, n * 0.002, 0.004);
    h.enamel
        .casting(face - n * 0.001, u * 0.041, v * 0.056, n * 0.001, 0.003);
    for x in [-1., 1.] {
        for y in [-1., 1.] {
            h.plated.screw(
                face + u * (0.036 * x) + v * (0.051 * y),
                n,
                0.0035,
                (x - y) * 0.58,
            );
        }
    }
    h.plated.revolve(
        centre,
        n,
        &[
            [0., 0.032],
            [0.004, 0.031],
            [0.005, 0.030],
            [0.005, 0.0285],
            [0., 0.028],
        ],
        48,
    );
    h.rubber
        .tube(centre, centre + n * 0.002, 0.0285, 0.0285, 48);
    let origin = centre + n * 0.0021 - v * 0.003;
    for i in -12..=12 {
        let a = i as f32 * 0.145;
        let d = u * a.sin() + v * a.cos();
        let width = if i % 4 == 0 { 0.0026 } else { 0.0013 };
        h.ivory.slab(
            origin + d * (0.025 - width),
            d * width,
            n.cross(d) * 0.00052,
            n * 0.0002,
        );
    }
    let window = origin - v * 0.008;
    h.plated
        .casting(window, u * 0.014, v * 0.004, n * 0.0005, 0.001);
    h.enamel
        .slab(window + n * 0.0007, u * 0.012, v * 0.003, n * 0.0003);
    h.plated
        .tube(origin, origin + n * 0.002, 0.0028, 0.0026, 18);
    let valve = face - v * 0.034 - u * 0.011;
    h.plated.tube(valve, valve + n * 0.007, 0.009, 0.009, 6);
    h.rubber.fluted(valve + n * 0.007, n, 0.010, 0.015, 16);
    h.plated.screw(valve + n * 0.022, n, 0.0047, 0.12);
    h.shell
        .casting(back - X * 0.008, Y * 0.038, Z * 0.029, X * 0.015, 0.002);
    let pipe = fair_curve(
        &[
            back,
            back - Z * 0.046,
            Vec3::new(-0.29, 0.46, -0.135),
            Vec3::new(-0.299, 0.542, -0.155),
            Vec3::new(-0.336, 0.690, -0.155),
        ],
        5,
    );
    h.plated.conduit(&pipe, 0.0058, 12);
    h.enamel.tube(back, back - Z * 0.024, 0.009, 0.011, 6);
}
