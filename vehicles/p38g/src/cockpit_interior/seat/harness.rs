//! The port ring lies across the slack lap belt in the two wing views.
//! The opposite one stands edge-on by the cheek. The part of each
//! strap below the edge of the scan follows the wall of the pan.

use crate::mesh::{Inside, MeshBuilder, fair_curve};
use glam::Vec3;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

pub(super) fn anchor(
    metal: &mut MeshBuilder,
    belts: &mut MeshBuilder,
    seam: &mut MeshBuilder,
    base: Vec3,
    side: f32,
) {
    let wall = base + Vec3::new(side * super::WIDTH, 0.122, 0.105);
    let inward = -X * side;
    metal.revolve(
        wall,
        inward,
        &[
            [-0.002, 0.015],
            [0.004, 0.016],
            [0.006, 0.013],
            [0.011, 0.012],
            [0.014, 0.009],
            [0.014, 0.],
        ],
        18,
    );
    metal.screw(wall + inward * 0.014, inward, 0.006, side);
    let (centre, axis, lift) = if side < 0. {
        (
            base + Vec3::new(-0.174, 0.151, 0.130),
            X,
            (Y * 0.71 + Z * 0.70).normalize(),
        )
    } else {
        (
            base + Vec3::new(0.203, 0.196, 0.119),
            (Z + Y * 0.23).normalize(),
            (Y - Z * 0.23).normalize(),
        )
    };
    let r = 0.038;
    let ring = (0..=36)
        .map(|i| {
            let (s, c) = (std::f32::consts::PI * i as f32 / 36.).sin_cos();
            centre + axis * c * r + lift * s * 0.030
        })
        .collect::<Vec<_>>();
    metal.conduit(&ring, 0.00315, 12);
    metal.tube(centre - axis * r, centre + axis * r, 0.0043, 0.0043, 20);
    for dir in [-1., 1.] {
        let p = centre + axis * (r * dir);
        metal.ellipsoid(p, Vec3::splat(0.0043), 14, 7);
    }
    let back = if side < 0. { -Y } else { inward };
    let wrap = axis.cross(back);
    let shoulder = wall + inward * 0.042 - Y * 0.037 + Z * 0.014;
    let path = fair_curve(
        &[
            shoulder,
            centre + back * 0.020 + wrap * 0.006,
            centre + wrap * 0.006,
            centre - back * 0.006,
            centre - wrap * 0.006,
            centre + back * 0.018 - wrap * 0.007,
            wall + inward * 0.021,
            wall + inward * 0.016 - Y * 0.034 - Z * 0.014,
            shoulder,
        ],
        5,
    );
    ribbon(belts, seam, &path, axis);
    buckle(metal, shoulder, axis, back);
}

fn ribbon(belts: &mut MeshBuilder, seam: &mut MeshBuilder, path: &[Vec3], axis: Vec3) {
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut rings = Vec::new();
    for (i, &at) in path.iter().enumerate() {
        let a = path.get(i.saturating_sub(1)).copied().unwrap_or(at);
        let b = path.get(i + 1).copied().unwrap_or(at);
        let tangent = (b - a).normalize_or(Vec3::Y);
        let up = tangent.cross(axis).normalize_or(Vec3::Z);
        let edge = up.cross(tangent) * 0.026;
        let n = up * 0.0013;
        left.push(at - edge * 0.90 + n);
        right.push(at + edge * 0.90 + n);
        rings.push(vec![
            at - edge,
            at - edge * 0.98 - n,
            at - n * 1.2,
            at + edge * 0.98 - n,
            at + edge,
            at + edge * 0.98 + n,
            at + n * 1.2,
            at - edge * 0.98 + n,
        ]);
    }
    belts.loft(&rings, true, Inside::Axis);
    for edge in [left, right] {
        seam.conduit(&edge, 0.00055, 6);
        for (i, pair) in edge.windows(2).enumerate() {
            if let &[a, b] = pair
                && i % 2 == 0
            {
                let shift = axis * 0.002;
                seam.tube(a + shift, b + shift, 0.00043, 0.00043, 6);
            }
        }
    }
}

fn buckle(metal: &mut MeshBuilder, c: Vec3, u: Vec3, v: Vec3) {
    for side in [-1., 1.] {
        let end = c + u * side * 0.030;
        metal.tube(end - v * 0.016, end + v * 0.016, 0.0035, 0.0035, 12);
        for t in [-1., 1.] {
            metal.ellipsoid(end + v * 0.016 * t, Vec3::splat(0.0035), 14, 8);
        }
    }
    for y in [-0.016, 0., 0.016] {
        let end = c + v * y;
        metal.tube(end - u * 0.030, end + u * 0.030, 0.0035, 0.0035, 14);
    }
}
