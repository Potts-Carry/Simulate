//! Off-axis upright and the curved neck beneath the trim dial.
//! Dimensions in this frame are millimetres. The four common rivets
//! triangulate to a 25.7 mm transverse pitch and two 38 mm steps.
//! The side pattern and hem are visible only in the port photograph.

use super::MeshBuilder;
use crate::mesh::Inside;
use glam::Vec3;
use std::f32::consts::FRAC_PI_2;

const RAKE: f32 = 0.148;
const HALF: f32 = 28.575;
const CORNER: f32 = 9.525;
const SPLIT: f32 = 12.7;
pub(super) const CUFF: f32 = -331.8;

fn forward() -> Vec3 {
    Vec3::new(0., RAKE.cos(), -RAKE.sin())
}

fn up() -> Vec3 {
    Vec3::new(0., RAKE.sin(), RAKE.cos())
}

pub(super) fn at(x: f32, depth: f32, height: f32) -> Vec3 {
    Vec3::new(0.26368, 0.501, 0.207) + (Vec3::X * x + forward() * depth + up() * height) * 0.001
}

pub(super) fn corners() -> impl Iterator<Item = (Vec3, Vec3)> {
    (0..4).flat_map(|i| {
        let x = if i == 0 || i == 3 { 1. } else { -1. };
        let y = if i < 2 { 1. } else { -1. };
        (0..=11).map(move |j| {
            let (s, c) = (FRAC_PI_2 * (i as f32 + j as f32 / 11.)).sin_cos();
            (Vec3::new(x, y, 0.), Vec3::new(c, s, 0.))
        })
    })
}

fn section(height: f32, inset: f32, flare: f32, reach: f32) -> Vec<Vec3> {
    corners()
        .map(|(q, n)| {
            let shoulder = if q.x < 0. { flare } else { 0. };
            let rise = ((height - SPLIT) / 64.).clamp(0., 1.);
            let depth = if q.y > 0. {
                reach
            } else {
                16.5 * rise * rise * (3. - 2. * rise)
            };
            let p = q * (HALF - CORNER) + n * (CORNER - inset);
            at(p.x - shoulder, p.y + HALF + depth, height)
        })
        .collect()
}

fn close(mesh: &mut MeshBuilder, rows: &[Vec<Vec3>]) {
    mesh.loft(rows, false, Inside::Winding);
    for (end, n) in [(rows.first(), -up()), (rows.last(), up())] {
        if let Some(ring) = end {
            let c = ring.iter().copied().sum::<Vec3>() / ring.len() as f32;
            mesh.cast_face(ring, c, n);
        }
    }
}

pub(super) fn upright(body: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let rows = [
        section(CUFF - 6., 1.1, 0., 0.),
        section(CUFF, 0., 0., 0.),
        section(SPLIT - 1.7, 0., 0., 0.),
        section(SPLIT - 0.85, 0.29, 0., 0.),
        section(SPLIT - 0.4, 1.05, 0., 0.),
        section(SPLIT + 1., 1.05, 0., 0.),
    ];
    close(body, &rows);
    for (row, height) in [0., -38.1, -76.2].into_iter().enumerate() {
        let middle = row == 1;
        if middle {
            rivet(metal, at(0., 0., height), -forward());
        } else {
            for x in [-12.7, 12.7] {
                rivet(metal, at(x, 0., height), -forward());
            }
        }
        let step = if middle { 12.7 } else { 9.525 };
        for dx in [-1., 1.] {
            for dy in [-1., 1.] {
                rivet(metal, at(dx * HALF, 25.4 + dy * step, height), Vec3::X * dx);
            }
        }
    }
}

fn rivet(metal: &mut MeshBuilder, p: Vec3, normal: Vec3) {
    metal.revolve(
        p,
        normal,
        &[
            [-0.00024, 0.],
            [-0.00024, 0.00355],
            [0.0004, 0.00357],
            [0.00135, 0.00337],
            [0.00215, 0.0027],
            [0.00265, 0.0017],
            [0.00286, 0.00078],
            [0.0029, 0.],
        ],
        16,
    );
}

// The broad fillet rolls into the underside of the cross arm. Its
// rear face follows the riveted flat, rather than the wheel spindle.
pub(super) fn elbow(skin: &mut MeshBuilder, metal: &mut MeshBuilder, dark: &mut MeshBuilder) {
    let mut rings = vec![
        section(SPLIT, 0.5, 0., 0.),
        section(SPLIT + 0.4, -0.55, 0., 0.),
        section(SPLIT + 1.5, -0.96, 0., 0.),
    ];
    for k in 1..=20 {
        let a = FRAC_PI_2 * k as f32 / 20.;
        let z = SPLIT + 1.5 + 88. * a.sin();
        let u = 83. * (1. - a.cos());
        rings.push(section(z, -0.96, u, 21.5 * a.sin()));
    }
    rings.push(section(119., -0.96, 83., 21.5));
    close(skin, &rings);
    pivot_bolt(metal, dark);
}

fn pivot_bolt(metal: &mut MeshBuilder, dark: &mut MeshBuilder) {
    let p = at(-27.7, 14.9, 81.1);
    let normal = -forward();
    let along = (Vec3::X + up() * 0.33).normalize();
    let w = normal.cross(along);
    dark.casting(
        p + along * 0.009,
        along * 0.0145,
        w * 0.0057,
        normal * 0.0018,
        0.0056,
    );
    metal.casting(
        p + along * 0.0068 + normal * 0.0013,
        along * 0.0117,
        w * 0.0048,
        normal * 0.0025,
        0.0045,
    );
    metal.revolve(
        p,
        normal,
        &[
            [-0.0003, 0.],
            [-0.0003, 0.009],
            [0.002, 0.009],
            [0.0027, 0.0086],
            [0.0027, 0.0068],
            [0.008, 0.0068],
            [0.00925, 0.0062],
            [0.0103, 0.0052],
            [0.0103, 0.],
        ],
        32,
    );
    dark.revolve(
        p,
        normal,
        &[
            [0.003, 0.0067],
            [0.003, 0.00725],
            [0.004, 0.00725],
            [0.004, 0.0067],
            [0.003, 0.0067],
        ],
        28,
    );
    metal.screw(p + normal * 0.0103, normal, 0.0045, 0.913);
}
