//! The wing negatives show the paired control boxes, a flexible line and a
//! narrow floor pedestal. Their depth and the paths behind the fittings are
//! inferred. Only the visible fasteners and indicator marks are represented.

use super::{Liners, bank, polyline, wall};
use glam::Vec3;

pub(super) fn populate(p: &mut Liners) {
    port_bank(p);
    port_fitting(p);
    lower_panel(p);
    switch_rail(p);
    trim_sector(p);
    pedestal(p);
    hose(p);
}

fn port_bank(p: &mut Liners) {
    let x = -0.292;
    p.skin
        .cuboid(Vec3::new(-0.405, 0.012, 0.16), Vec3::new(x, 0.221, 0.304));
    p.enamel.cuboid(
        Vec3::new(x, 0.021, 0.17),
        Vec3::new(x + 0.005, 0.211, 0.293),
    );
    for y in [0.041, 0.194] {
        for z in [0.18, 0.282] {
            let c = Vec3::new(x + 0.005, y, z);
            p.metal.tube(c, c + 0.002 * Vec3::X, 0.004, 0.003, 12);
        }
    }
    for i in 0..4 {
        let base = Vec3::new(x + 0.006, 0.072, 0.186 + 0.022 * i as f32);
        p.metal.tube(base, base + Vec3::X * 0.004, 0.008, 0.007, 6);
        p.metal.tube(
            base,
            base + Vec3::new(0.025, 0.0, 0.008),
            0.0025,
            0.0032,
            10,
        );
    }
    for y in [0.111, 0.159] {
        let c = Vec3::new(x + 0.005, y, 0.244);
        p.metal.tube(c, c + 0.005 * Vec3::X, 0.019, 0.019, 24);
        p.fittings.tube(c, c + 0.032 * Vec3::X, 0.016, 0.014, 24);
        for i in 0..20 {
            let angle = std::f32::consts::TAU * i as f32 / 20.0;
            let ray = Vec3::new(0., angle.cos(), angle.sin());
            p.fittings.tube(
                c + 0.015 * ray,
                c + 0.032 * Vec3::X + 0.014 * ray,
                0.0013,
                0.0012,
                8,
            );
        }
    }
    for i in 0..6 {
        let c = Vec3::new(x - 0.013, 0.054 + 0.026 * i as f32, 0.304);
        p.metal.tube(c, c + Vec3::Z * 0.005, 0.007, 0.006, 8);
        p.fittings
            .tube(c, c + Vec3::new(0.005, 0.0, 0.02), 0.004, 0.005, 12);
    }
    let c = Vec3::new(x + 0.012, 0.125, 0.163);
    polyline(
        &mut p.loom,
        &[
            c,
            c + 0.025 * Vec3::X,
            c + Vec3::new(0.038, 0.0, -0.024),
            c + Vec3::new(0.032, 0., -0.134),
            c + Vec3::new(0.018, 0.015, -0.148),
            c + Vec3::new(-0.004, 0.023, -0.15),
        ],
        0.009,
        12,
    );
}

fn switch_rail(p: &mut Liners) {
    for i in 0..7 {
        let c = bank(0.344, 0.032 + i as f32 * 0.03, 0.410);
        p.metal.tube(c, c + 0.006 * Vec3::Z, 0.009, 0.008, 6);
    }
    for y in [0.027, 0.157] {
        let tip = bank(0.357, y, 0.41);
        let high = tip + Vec3::Z * 0.027;
        p.metal.tube(tip, high, 0.002, 0.002, 10);
        p.metal.tube(high, high + Vec3::Y * 0.053, 0.002, 0.002, 10);
        p.metal.tube(
            tip + Vec3::Y * 0.053,
            high + Vec3::Y * 0.053,
            0.002,
            0.002,
            10,
        );
    }
    for side in [-1.0, 1.0] {
        let mut loom = Vec::new();
        for (y, z) in [
            (0.79, 0.40),
            (0.67, 0.44),
            (0.61, 0.452),
            (0.551, 0.432),
            (0.518, 0.38),
            (0.515, 0.28),
            (0.50, 0.23),
        ] {
            let pt = wall(side, y, z, 0.019);
            loom.push(pt);
            p.metal
                .tube(pt, pt + Vec3::X * (side * 0.018), 0.005, 0.005, 10);
        }
        polyline(&mut p.metal, &loom, 0.004, 12);
    }
}

fn trim_sector(p: &mut Liners) {
    let x = -0.287;
    p.enamel.cuboid(
        Vec3::new(x - 0.005, 0.28, -0.067),
        Vec3::new(x, 0.42, 0.042),
    );
    let c = Vec3::new(x, 0.34, -0.007);
    p.metal.tube(c, c + Vec3::X * 0.003, 0.044, 0.043, 32);
    p.fittings.tube(c, c + Vec3::X * 0.005, 0.039, 0.038, 32);
    for i in 0..17 {
        let angle = (i as f32 - 8.0) * 0.15;
        let v = Vec3::new(0., angle.sin(), angle.cos());
        let at = c + Vec3::X * 0.0055 + v * 0.032;
        p.metal.slab(
            at,
            Vec3::X * 0.0006,
            v * if i % 4 == 0 { 0.005 } else { 0.002 },
            v.cross(Vec3::X) * 0.001,
        );
    }
    let needle = c + Vec3::X * 0.006;
    p.metal.tube(
        needle,
        needle + Vec3::new(0., -0.012, 0.026),
        0.003,
        0.001,
        8,
    );
    let axle = Vec3::new(x, 0.315, 0.079);
    p.metal.tube(axle, axle + Vec3::X * 0.032, 0.009, 0.008, 12);
    p.skin
        .ellipsoid(axle + Vec3::X * 0.036, Vec3::splat(0.013), 14, 10);
}

fn pedestal(p: &mut Liners) {
    // The forward end sits under the valve bank. The top follows the floor step.
    p.enamel.cuboid(
        Vec3::new(-0.064, 0.311, -0.307),
        Vec3::new(0.074, 0.691, -0.214),
    );
    for x in [-0.054, 0.064] {
        for y in [0.327, 0.451, 0.579, 0.674] {
            let at = Vec3::new(x, y, -0.214);
            p.metal.tube(at, at + Vec3::Z * 0.002, 0.004, 0.004, 8);
        }
    }
    let base = Vec3::new(0.005, 0.571, -0.214);
    p.metal.tube(base, base + Vec3::Z * 0.008, 0.056, 0.054, 36);
    p.fittings
        .tube(base, base + Vec3::Z * 0.011, 0.048, 0.048, 36);
    for i in 0..12 {
        let a = std::f32::consts::TAU * i as f32 / 12.0;
        let v = Vec3::new(a.cos(), a.sin(), 0.);
        let c = base + v * 0.04 + Vec3::Z * 0.0115;
        p.metal
            .slab(c, v * 0.004, v.cross(Vec3::Z) * 0.001, Vec3::Z * 0.0006);
    }
    p.metal.tube(base, base + Vec3::Z * 0.021, 0.016, 0.014, 18);
    let at = base + Vec3::Z * 0.02;
    p.fittings
        .tube(at - Vec3::Y * 0.031, at + Vec3::Y * 0.031, 0.011, 0.007, 16);
    for y in [0.385, 0.44] {
        let c = Vec3::new(-0.026, y, -0.214);
        p.metal.tube(c, c + Vec3::Z * 0.012, 0.011, 0.01, 6);
        let tip = c + Vec3::new(0.0, -0.007, 0.032);
        p.metal.tube(c, tip, 0.002, 0.003, 8);
        p.fittings.ellipsoid(tip, Vec3::splat(0.006), 10, 6);
    }
}

fn hose(p: &mut Liners) {
    let a = Vec3::new(-0.057, 0.692, -0.134);
    let b = Vec3::new(0.054, 0.358, -0.210);
    let curve = |t: f32| a.lerp(b, t) + Vec3::new(0.024, -0.035, 0.109) * (t * (1. - t) * 4.);
    let path: Vec<_> = (0..=36).map(|i| curve(i as f32 / 36.)).collect();
    polyline(&mut p.loom, &path, 0.013, 12);
    for i in 0..46 {
        let t = i as f32 / 46.;
        p.fittings
            .tube(curve(t), curve(t + 0.009), 0.015, 0.015, 14);
    }
    for t in [0., 0.045, 0.91, 0.955] {
        p.metal.tube(curve(t), curve(t + 0.041), 0.016, 0.016, 16);
    }
}

/// The cylindrical fitting above the quadrant is visible from both wings.
/// The bracket is hidden behind the rim in the port view.
fn port_fitting(p: &mut Liners) {
    let foot = Vec3::new(-0.293, 0.309, 0.506);
    let axis = Vec3::new(0.09, 0.04, 1.0).normalize();
    let mouth = foot + axis * 0.091;
    let post = wall(-1.0, 0.322, 0.49, 0.012);
    p.enamel
        .slab(post, Vec3::X * 0.007, Vec3::Y * 0.016, Vec3::Z * 0.035);
    p.metal.tube(post, foot, 0.008, 0.008, 16);
    p.fittings.ellipsoid(foot, Vec3::splat(0.018), 18, 10);
    p.enamel.tube(foot, mouth, 0.019, 0.022, 24);
    for (start, end, r) in [
        (0.009, 0.015, 0.022),
        (0.08, 0.083, 0.023),
        (0.09, 0.093, 0.023),
    ] {
        p.metal
            .tube(foot + axis * start, foot + axis * end, r, r, 28);
    }
    p.fittings
        .tube(mouth, mouth + axis * 0.0025, 0.018, 0.018, 24);
    p.loom.tube(mouth, mouth + axis * 0.003, 0.012, 0.012, 24);
    let wire = [
        foot,
        foot - Vec3::Z * 0.024,
        post - Vec3::Z * 0.058,
        wall(-1.0, 0.29, 0.366, 0.023),
        wall(-1.0, 0.193, 0.348, 0.026),
        Vec3::new(-0.386, 0.172, 0.298),
    ];
    polyline(&mut p.loom, &wire, 0.004, 10);
}

/// Box below the switch row, with a recessed rectangular face and retaining lip.
fn lower_panel(p: &mut Liners) {
    let centre = Vec3::new(0.091, 0.785, -0.148);
    let x = Vec3::X;
    let y = Vec3::Y;
    let z = Vec3::Z;
    p.enamel.slab(centre, 0.065 * x, 0.032 * y, 0.058 * z);
    let front = centre - 0.033 * y;
    p.metal.slab(front, 0.049 * x, 0.0015 * y, 0.033 * z);
    for sign in [-1., 1.] {
        p.fittings
            .slab(front + sign * 0.035 * z, 0.052 * x, 0.004 * y, 0.002 * z);
        p.fittings
            .slab(front + sign * 0.051 * x, 0.002 * x, 0.004 * y, 0.036 * z);
        for dz in [-0.046, 0.046] {
            let c = front + 0.056 * x * sign + z * dz;
            p.metal.tube(c, c - y * 0.003, 0.004, 0.003, 10);
        }
    }
    p.metal
        .tube(centre - z * 0.058, centre - z * 0.066, 0.013, 0.012, 8);
    let start = centre - z * 0.066;
    polyline(
        &mut p.loom,
        &[
            start,
            start - z * 0.018,
            start - z * 0.035 + y * 0.017,
            start - z * 0.035 + y * 0.116,
            start - z * 0.1 + y * 0.12,
        ],
        0.008,
        10,
    );
}
