//! Transverse heel roll, curved pan and raised edge of the pressing.

use super::{HALF_SPAN, Inside, LEAN, MeshBuilder, Vec3, X, Y, Z};
use crate::mesh::plate::punched_plate;
use glam::Quat;
use std::f32::consts::PI;

const START: f32 = -0.020;
const SPRING: f32 = 0.0391;
const PITCH: f32 = 0.0381;

fn arch(t: f32) -> [f32; 2] {
    let (s, c) = (PI * t).sin_cos();
    [-HALF_SPAN * c, SPRING + HALF_SPAN * s]
}

pub(super) fn formed(heel: Vec3, edge: &mut MeshBuilder, bright: &mut MeshBuilder) -> MeshBuilder {
    let face = heel + Vec3::new(0., 0.0696, 0.02365);
    let rotation = Quat::from_rotation_x(-LEAN);
    let up = rotation * Z;
    let mut outline = vec![[-HALF_SPAN, START]];
    outline.extend((0..=48).map(|i| arch(i as f32 / 48.)));
    outline.push([HALF_SPAN, START]);
    let mut holes = Vec::new();
    for h in [0., SPRING] {
        for x in [-PITCH, 0., PITCH] {
            holes.push(([x, h], 0.0133));
        }
    }
    for x in [-PITCH * 0.5, PITCH * 0.5] {
        holes.push(([x, 0.0735], 0.0133));
    }
    let mut plate = punched_plate(&outline, 0.0017, &holes).placed(face, rotation);
    let normal = X.cross(up);
    for ([x, z], r) in holes {
        // The narrow turned edge catches the light only from one side.
        edge.revolve(
            face + X * x + up * z,
            normal,
            &[
                [-0.0016, r],
                [-0.0016, r + 0.0015],
                [0.0017, r + 0.0015],
                [0.0021, r + 0.0009],
                [0.0019, r + 0.0003],
                [0.0014, r],
                [-0.0016, r],
            ],
            48,
        );
    }
    let toe = face + up * START;
    bend(&mut plate, heel, toe, up);
    returns(edge, bright, heel, face, up);
    plate
}

fn pan(heel: Vec3, end: Vec3, up: Vec3, t: f32) -> Vec3 {
    let heel_tangent = heel + Y * 0.034 - Z * 0.001;
    let top_tangent = end - up * 0.020;
    let a = 1. - t;
    heel * (a * a * a)
        + heel_tangent * (3. * a * a * t)
        + top_tangent * (3. * a * t * t)
        + end * t * t * t
}

fn bend(plate: &mut MeshBuilder, heel: Vec3, edge: Vec3, up: Vec3) {
    let pt = |t| pan(heel, edge, up, t);
    let rows: Vec<_> = (0..=32)
        .map(|k| {
            let t = k as f32 / 32.;
            let along = (pt(t + 0.001) - pt(t - 0.001)).normalize();
            let p = pt(t) + up * 0.00055;
            let n = X.cross(along) * (0.00168 + 0.00015 * (1. - t));
            let w = X * HALF_SPAN;
            vec![p - w - n, p + w - n, p + w + n, p - w + n]
        })
        .collect();
    plate.loft(&rows, true, Inside::Axis);
}

fn returns(edge: &mut MeshBuilder, bright: &mut MeshBuilder, heel: Vec3, face: Vec3, up: Vec3) {
    let n = X.cross(up);
    let mut rows = Vec::new();
    let mut bead = Vec::new();
    let border = |side: f32| {
        let dx = X * side * HALF_SPAN;
        let end = face + up * START;
        let toe = face + up * SPRING;
        let start = heel + Z * 0.005;
        let top = toe + n * 0.031;
        let mut section = Vec::new();
        for j in 0..=10 {
            let t = j as f32 / 10.;
            let lo = pan(heel, end, up, t);
            let hi = start.lerp(heel + Vec3::new(0., 0.025, 0.030), t);
            section.push((lo + dx, hi + dx, X * side));
        }
        for j in 1..=10 {
            let t = j as f32 / 10.;
            let lo = end.lerp(toe, t);
            let hi = (heel + Vec3::new(0., 0.025, 0.030)).lerp(top, t) - Y * 0.002 * (PI * t).sin();
            section.push((lo + dx, hi + dx, X * side));
        }
        section
    };
    let mut strip = border(-1.);
    for k in 1..48 {
        let t = k as f32 / 48.;
        let [x, z] = arch(t);
        let p = face + X * x + up * z;
        let radial = (X * x + up * (z - SPRING)).normalize();
        let high = p + n * (0.010 + 0.021 * (1. - (PI * t).sin()).powi(2));
        strip.push((p, high, radial));
    }
    strip.extend(border(1.).into_iter().rev());
    for (lo, hi, out) in strip {
        let r = out * 0.0014;
        rows.push(vec![lo - r, lo + r, hi + r, hi - r]);
        bead.push(hi);
    }
    edge.folded_channel(&rows);
    bright.conduit(&bead, 0.00165, 12);
}
