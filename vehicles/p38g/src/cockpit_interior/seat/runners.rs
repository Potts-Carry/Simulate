//! Inferred supports below the pan. Both shoes follow the cabin floor
//! over the arched nose well, including the flat where the arch ends.

use super::WIDTH;
use crate::cockpit_reservation::CockpitInteriorContract;
use crate::mesh::{Inside, MeshBuilder};
use glam::Vec3;
use std::f32::consts::TAU;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

pub(super) fn pair(c: &CockpitInteriorContract, base: Vec3) -> MeshBuilder {
    let mut metal = MeshBuilder::new();
    for sign in [-1., 1.] {
        let runner = base + Vec3::new(0.150 * sign, 0., -0.029);
        metal.casting(runner + Y * 0.147, Y * 0.143, Z * 0.014, X * 0.012, 0.005);
        metal.casting(
            runner + Y * 0.147 - Z * 0.013,
            Y * 0.144,
            X * 0.016,
            Z * 0.0025,
            0.004,
        );
        let side = X * sign;
        for (dy, dz) in [(0.040, 0.040), (0.240, 0.105)] {
            let high = runner + Y * dy;
            let axle = base + Vec3::new(sign * WIDTH, dy, dz);
            support(&mut metal, high, axle, side);
            shoe(&mut metal, c, high, side);
        }
    }
    metal
}

fn support(metal: &mut MeshBuilder, high: Vec3, axle: Vec3, side: Vec3) {
    let shoulder = high + side * 0.088;
    let top = shoulder + Z * ((axle.z - shoulder.z) * 0.64);
    metal.tube(high, shoulder + side * 0.002, 0.0093, 0.0093, 18);
    metal.tube(shoulder - Z * 0.002, top + Z * 0.002, 0.0094, 0.008, 18);
    metal.tube(top - side * 0.003, axle + side * 0.008, 0.008, 0.0075, 18);
    let leg = high + side * 0.008;
    metal.tube(leg, shoulder + Z * 0.011, 0.0068, 0.006, 16);
    metal.revolve(
        axle,
        side,
        &[
            [-0.003, 0.],
            [-0.003, 0.005],
            [-0.002, 0.006],
            [0.002, 0.006],
            [0.003, 0.010],
            [0.012, 0.010],
            [0.014, 0.007],
            [0.014, 0.],
        ],
        20,
    );
    metal.screw(axle - side * 0.003, -side, 0.0038, axle.y * 37.);
}

fn shoe(metal: &mut MeshBuilder, c: &CockpitInteriorContract, high: Vec3, side: Vec3) {
    let foot = |p: Vec3| p.with_z(super::super::floor_skin(c, p.x, p.y));
    let h = foot(high);
    let rows = [(0.015, 0.), (0.015, 0.004), (0.012, 0.006), (0.009, 0.007)].map(|(r, z)| {
        (0..24)
            .map(|i| {
                let (s, k) = (TAU * i as f32 / 24.).sin_cos();
                foot(high + (X * k + Y * s * 1.53) * r) + Z * z
            })
            .collect()
    });
    metal.loft(&rows, true, Inside::Winding);
    // A level cylinder end would project through the uphill edge
    // of the shoe. The lower rim follows its mating face.
    let post = [false, true].map(|top| {
        (0..18)
            .map(|i| {
                let (s, k) = (TAU * i as f32 / 18.).sin_cos();
                let d = X * k + Y * s;
                if top {
                    high + d * 0.010
                } else {
                    foot(high + d * 0.009) + Z * 0.004
                }
            })
            .collect()
    });
    metal.loft(&post, true, Inside::Winding);
    metal.tube(high - Z * 0.021, high - Z * 0.014, 0.012, 0.012, 20);
    for s in [-1., 1.] {
        let p = foot(h + Y * 0.016 * s);
        metal.tube(p + Z * 0.001, p + Z * 0.007, 0.004, 0.004, 6);
        metal.screw(p + Z * 0.007, Z, 0.0031, side.x * s);
    }
}
