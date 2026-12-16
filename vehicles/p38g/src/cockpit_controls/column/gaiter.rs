//! Sloping mouth of the canvas cover and its stationary floor welt.
//! The outer folds and double seam follow Z-4972. The inner cloth and
//! the overlap that hides the moving edge in pitch are inferred.

use std::f32::consts::TAU;

use super::{
    MeshBuilder,
    pedestal::{self, CUFF},
    pivot,
};
use crate::mesh::Inside;
use glam::Vec3;

// The port exposure puts two bright heads on the same buttock line,
// 38 mm apart on the tread plane. The aft chamfer clears the arch
// under the footway. The backing and the hidden return are inferred.
const FOOTWAY: f32 = super::super::floor::FOOTWAY_Z;

fn border(inset: f32, z: f32) -> Vec<Vec3> {
    let d = inset * 0.001;
    let corners = [
        (0.361 - d, 0.47977 - d, 18),
        (0.138 + d, 0.47977 - d, 8),
        (0.138 + d, 0.404 + 0.42 * d, 9),
        (0.226 + 0.38 * d, 0.320 + d, 12),
        (0.361 - d, 0.320 + d, 14),
    ];
    let mut row = Vec::new();
    for (&(x, y, steps), &(u, v, _)) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        let a = Vec3::new(x, y, FOOTWAY + z * 0.001);
        let b = Vec3::new(u, v, a.z);
        for k in 0..steps {
            row.push(a.lerp(b, k as f32 / steps as f32));
        }
    }
    row
}

pub(super) fn clamps() -> MeshBuilder {
    let mut metal = MeshBuilder::new();
    let rings = [
        border(0., -1.),
        border(0., 1.55),
        border(0.67, 2.1),
        border(10.5, 2.1),
        border(11.75, 1.7),
        border(11.75, -1.),
        border(0., -1.),
    ];
    metal.loft(&rings, false, Inside::Winding);
    for (x, y) in [
        (144., 444.),
        (144., 405.9),
        (161., 474.),
        (331., 474.),
        (355., 444.),
        (355., 405.9),
        (355., 367.8),
    ] {
        metal.screw(
            Vec3::new(x * 0.001, y * 0.001, FOOTWAY + 0.0021),
            Vec3::Z,
            0.00365,
            y * 0.73,
        );
    }
    metal
}

// A turned-under lip bridges the moving canvas and the fixed apron.
pub(super) fn skirt() -> MeshBuilder {
    let mut welt = MeshBuilder::new();
    let outside = border(10., 0.);
    let origin = Vec3::new(0.262, 0.422, FOOTWAY);
    let row = |w: f32, d: f32, h: f32, y: f32, fold: f32| {
        outside
            .iter()
            .map(|p| {
                let a = (p.y - origin.y).atan2(p.x - origin.x);
                let (s, c) = a.sin_cos();
                let ripple = fold * ((a * 7.).sin() + 0.27 * (a * 13.).cos());
                let dx = w * c + ripple * c * 0.5;
                let dy = d * s + ripple * s * 0.5;
                Vec3::new(origin.x + dx, y + dy, FOOTWAY + h + ripple)
            })
            .collect::<Vec<Vec3>>()
    };
    let rings = [
        outside.clone(),
        border(10., 1.4),
        border(14., 2.),
        row(0.069, 0.058, 0.007, 0.426, 0.003),
        row(0.066, 0.063, 0.016, 0.429, 0.003),
        row(0.060, 0.065, 0.026, 0.432, 0.002),
        row(0.053, 0.057, 0.032, 0.431, 0.001),
        row(0.045, 0.047, 0.032, 0.430, 0.),
        row(0.029, 0.032, 0.015, 0.425, 0.),
        row(0.025, 0.028, 0.000, 0.424, 0.),
        row(0.054, 0.035, -0.002, 0.42, 0.),
        outside,
    ];
    welt.loft(&rings, false, Inside::Winding);
    welt
}

fn drape(q: Vec3, n: Vec3, a: f32, t: f32, inside: f32) -> Vec3 {
    let edge = q * 19.05 + n * (10.75 - inside);
    let neck = pedestal::at(edge.x, edge.y + 28.575, CUFF);
    let u = 1. - t;
    let (s, c) = a.sin_cos();
    let waist = t * u;
    let toe = pivot() + Vec3::new(0.006, -0.046, 0.0856);
    let flare = 24. * waist * (0.85 + 0.45 * t);
    let flutes = (3. * a + t).sin() * 0.39
        + (5. * a - 1.3 * t).cos() * 0.53
        + (8. * a + 1.84 * t).sin() * 0.65
        + (13. * a - 1.59 * t).sin() * 0.18;
    let roll = (t * 11. + 4. * a).sin() * 0.42 + (t * 16. + 2. * a).sin() * 0.27;
    let crease = (4. * a - 0.23).cos().max(0.).powi(8);
    let wrinkles = u * (6.2 * flutes + 3.9 * roll) + 2.5 * waist * (a + 9. * t).cos();
    // Relieve the inboard quarter over the rounded nose wheel well.
    let relief = 6. * s.max(0.) + 10. * (-0.64 * c - 0.768 * s).max(0.).powi(8);
    let radial = flare + wrinkles - 8. * crease * waist;
    let hem = Vec3::new((62. - inside) * c, (76. - inside) * s, relief);
    let rumple = Vec3::new(c * radial, s * radial, waist * (a * 3. + t * 7.).sin() * 9.);
    (toe + hem * 0.001).lerp(neck, t) + rumple * 0.001
}

fn ring(t: f32, inside: f32) -> Vec<Vec3> {
    pedestal::corners()
        .enumerate()
        .map(|(i, (q, n))| {
            let a = TAU * (i as f32 + 0.5) / 48.;
            drape(q, n, a, t, inside)
        })
        .collect()
}

pub(super) fn gaiter() -> MeshBuilder {
    let mut canvas = MeshBuilder::new();
    let mut cloth: Vec<_> = (0..=32).map(|k| ring(k as f32 / 32., 0.)).collect();
    for k in [5, 17, 29, 41] {
        for offset in [-1., 1.] {
            let seam: Vec<_> = cloth
                .iter()
                .take(32)
                .filter_map(|row| {
                    let p = row.get(k)?;
                    let dir = (*row.get(k + 1)? - *row.get(k - 1)?).normalize_or(Vec3::X);
                    Some(*p + dir * (offset * 0.00198))
                })
                .collect();
            canvas.conduit(&seam, 0.00127, 8);
        }
    }
    cloth.extend((0..=32).rev().map(|k| ring(k as f32 / 32., 1.61)));
    cloth.push(ring(0., 0.));
    canvas.loft(&cloth, false, Inside::Winding);
    canvas
}
