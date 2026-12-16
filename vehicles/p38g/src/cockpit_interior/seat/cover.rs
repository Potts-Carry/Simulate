//! Only the port image resolves the seat cover. Its round insert
//! constrains the tilt. Its depth assumes the insert is on centre.

use crate::mesh::{Inside, MeshBuilder};
use glam::Vec3;
use std::f32::consts::TAU;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

pub(super) fn recess(base: Vec3, metal: &mut MeshBuilder) -> MeshBuilder {
    let p = base + Vec3::new(0., 0.1053, 0.0711);
    let mut plate = MeshBuilder::new();
    // The pressed rim stands proud of the flat field. Its inner edge
    // returns downwards, so it must retain the winding round the fold.
    let rows = [
        (0., -0.042),
        (0., -0.002),
        (0.0009, 0.0015),
        (0.002, 0.0032),
        (0.004, 0.0032),
        (0.006, 0.0015),
        (0.009, 0.),
    ]
    .map(|(d, z)| {
        (0..96)
            .map(|i| {
                let (s, c) = (TAU * i as f32 / 96.).sin_cos();
                let q = |v: f32| v.signum() * v.abs().powf(0.355);
                p + X * (0.013 + (0.095 - d) * q(c)) + Y * (0.076 - d) * q(s) + Z * z
            })
            .collect()
    });
    plate.loft(&rows, true, Inside::Winding);
    hatch(&mut plate, p);
    metal.revolve(
        p,
        Z,
        &[
            [0.001, 0.],
            [0.001, 0.0263],
            [0.0016, 0.0263],
            [0.0021, 0.0256],
            [0.0021, 0.],
        ],
        64,
    );
    for side in [-1., 1.] {
        for (u, v, r, h) in [
            (0.070, 0.048, 0.003, 0.0008),
            (0.052, -0.022, 0.0048, 0.002),
        ] {
            let at = p + (X * u + Y * v) * side;
            plate.tube(at, at + Z * h, r * 2.6, r * 2.1, 24);
            metal.screw(at + Z * h, Z, r, side * 0.57);
        }
    }
    plate
}

fn hatch(plate: &mut MeshBuilder, p: Vec3) {
    let profile = [
        (0.048, 0.046),
        (-0.048, 0.046),
        (-0.075, 0.016),
        (-0.075, -0.016),
        (-0.048, -0.046),
        (0.048, -0.046),
        (0.075, -0.016),
        (0.075, 0.016),
    ];
    let rows = [(-0.0012, 1.), (0.0007, 1.), (0.0016, 0.985)].map(|(h, k)| {
        profile
            .map(|(a, b)| p + (X * a + Y * b) * k + Z * h)
            .to_vec()
    });
    plate.loft(&rows, true, Inside::Winding);
}
