//! Moulded control rim. Its radius through the handholds and the
//! flatter lower arc are constrained by the two wing negatives. The
//! shallow dish is also visible over the column in Z-4986.

use super::{MeshBuilder, Vec3, axle, hub};
use crate::mesh::Inside;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const END: f32 = 1.015;
const SHOULDER: f32 = 1.226;
const SECTIONS: usize = 196;
const FACETS: usize = 24;

fn centre(t: f32) -> Vec3 {
    let (s, c) = t.sin_cos();
    let width = 0.1713 - 0.00345 * c + 0.00788 * c * c;
    let height = 0.02426 + 0.14413 * c;
    let dish = 0.0015 * c - 0.00085;
    hub() + Vec3::X * (s * width) + Vec3::X.cross(axle()) * height + axle() * dish
}

fn tangent(t: f32) -> Vec3 {
    (centre(t + 0.001) - centre(t - 0.001)).normalize()
}

fn angle(i: usize) -> f32 {
    END + (TAU - 2. * END) * i as f32 / SECTIONS as f32
}

fn section(t: f32) -> Vec<Vec3> {
    let p = centre(t);
    let n = tangent(t);
    let side = n.cross(axle()).normalize();
    let along = side.cross(n);
    let grip = t.min(TAU - t);
    let taper = ((1.99 - grip) * 3.7).clamp(0., 1.);
    let r = 0.00785 + 0.00088 * taper;
    let pitch = (grip - 1.31) / 0.167;
    // Four scallops run into the inner wall without breaking the
    // highlight along the outside of the wheel.
    let bumps = if (0.0..=4.0).contains(&pitch) {
        0.0023 * (PI * pitch).sin().powi(4)
    } else {
        0.
    };
    (0..FACETS)
        .map(|a| {
            let (s, c) = (TAU * a as f32 / FACETS as f32).sin_cos();
            let size = r + bumps * (-s).max(0.).powi(4);
            p + (side * s + along * c) * size
        })
        .collect()
}

pub(super) fn build() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let rings: Vec<_> = (0..=SECTIONS).map(|i| section(angle(i))).collect();
    mesh.loft(&rings, false, Inside::Axis);
    if let (Some(first), Some(last)) = (rings.first(), rings.last()) {
        tip(&mut mesh, first, END, -1.);
        tip(&mut mesh, last, angle(SECTIONS), 1.);
    }
    mesh
}

fn tip(mesh: &mut MeshBuilder, rim: &[Vec3], angle: f32, sign: f32) {
    let origin = centre(angle);
    let axis = sign * tangent(angle);
    let mut rows = vec![rim.to_vec()];
    for i in 1..8 {
        let (s, c) = (FRAC_PI_2 * i as f32 / 8.).sin_cos();
        let p = origin + axis * (s * 0.0071);
        rows.push(rim.iter().map(|&v| p + (v - origin) * c).collect());
    }
    mesh.loft(&rows, false, Inside::Axis);
    let pole = origin + axis * 0.0071;
    if let Some(ring) = rows.last() {
        for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            mesh.polygon(&[pole, a, b], axis);
        }
    }
}

pub(super) fn arms(spokes: &mut MeshBuilder) {
    for t in [TAU - SHOULDER, PI, SHOULDER] {
        let line = centre(t) - hub();
        let end = line.length();
        let lower = t == PI;
        let scale = if lower { 0.726 } else { 1. };
        let root = if lower { 0.023 } else { 0.0245 };
        let profile = [
            (root, 0.),
            (root, 0.018),
            (0.034, 0.0142),
            (0.042, 0.0108),
            (0.056, 0.00835),
            (0.073, 0.00745),
            (end - 0.027, 0.00668),
            (end - 0.018, 0.00714),
            (end - 0.013, 0.0082),
            (end - 0.009, 0.01035),
            (end - 0.006, 0.01113),
            (end - 0.003, 0.0095),
            (end - 0.001, 0.00765),
            (end - 0.001, 0.),
        ]
        .map(|(d, r)| [d, r * scale]);
        spokes.revolve(hub(), line / end, &profile, 32);
    }
}
