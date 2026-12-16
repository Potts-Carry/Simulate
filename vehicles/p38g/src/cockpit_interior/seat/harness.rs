//! The half-ellipses seen on the seat pan have the same span. The port
//! one is constrained by both wing plates. Only the port camera resolves
//! the other, so its depth depends on the width of the pan.

mod pull;
mod web;

use crate::mesh::{Inside, MeshBuilder};
use glam::Vec3;
use std::f32::consts::{PI, TAU};

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const REACH: f32 = 0.0277;
const SPAN: f32 = 0.040;

struct Lay {
    ring: Vec3,
    across: Vec3,
    forward: Vec3,
    face: Vec3,
    run: f32,
    drop: f32,
    sag: f32,
}

impl Lay {
    fn new(port: bool) -> Self {
        let (ring, across, run, drop, sag) = if port {
            (
                Vec3::new(-0.165, 0.0746, 0.04985),
                Vec3::new(0.9728, -0.2142, 0.0884),
                0.0615,
                -0.018,
                0.004,
            )
        } else {
            (
                Vec3::new(0.20434, 0.10408, 0.05725),
                Vec3::new(0.3475, -0.0019, 0.9377),
                0.077,
                0.0006,
                0.0068,
            )
        };
        let across = across.normalize();
        let face = across.cross(Y).normalize();
        Self {
            ring,
            across,
            forward: face.cross(across),
            face,
            run,
            drop,
            sag,
        }
    }

    fn heel(&self) -> Vec3 {
        self.ring - self.forward * self.run + self.face * self.drop
    }

    fn half_ring(&self, mesh: &mut MeshBuilder) {
        let a = self.across;
        let f = self.forward;
        let row = |theta: f32| {
            let (s, c) = theta.sin_cos();
            let p = self.ring - a * (SPAN * c) + f * (REACH * s);
            let radial = (f * SPAN * s - a * REACH * c).normalize();
            (0..16)
                .map(|j| {
                    let (sn, cs) = (TAU * j as f32 / 16.).sin_cos();
                    p + (self.face * cs + radial * sn) * 0.00315
                })
                .collect::<Vec<_>>()
        };
        let rings: Vec<_> = (0..=48).map(|i| row(PI * i as f32 / 48.)).collect();
        mesh.loft(&rings, false, Inside::Axis);
        // Both tangents point into the bar, not along the straight chord.
        for end in [rings.first(), rings.last()].into_iter().flatten() {
            mesh.polygon(end, -f);
        }
        mesh.tube(
            self.ring - a * SPAN,
            self.ring + a * SPAN,
            0.0036,
            0.0036,
            18,
        );
        for side in [-1., 1.] {
            let axis = a * side;
            mesh.revolve(
                self.ring + axis * SPAN,
                axis,
                &[
                    [-0.010, 0.0035],
                    [-0.0095, 0.0042],
                    [-0.0087, 0.0047],
                    [-0.0078, 0.0047],
                    [-0.007, 0.0041],
                    [-0.0055, 0.0041],
                    [-0.005, 0.005],
                    [-0.0038, 0.0055],
                    [0.0008, 0.0055],
                    [0.0027, 0.005],
                    [0.0044, 0.0034],
                    [0.005, 0.],
                    [-0.010, 0.],
                    [-0.010, 0.0035],
                ],
                20,
            );
        }
    }
}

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
            [-0.002, 0.],
            [-0.002, 0.015],
            [0.004, 0.016],
            [0.006, 0.013],
            [0.011, 0.012],
            [0.014, 0.009],
            [0.014, 0.],
        ],
        24,
    );
    metal.screw(wall + inward * 0.014, inward, 0.006, side);
    let lay = Lay::new(side < 0.);
    lay.half_ring(metal);
    web::looped(&lay, belts, seam);
    anchor_plate(metal, &lay, wall, inward);
    if side < 0. {
        pull::folded(&lay, metal, belts, seam);
    }
}

fn anchor_plate(metal: &mut MeshBuilder, lay: &Lay, wall: Vec3, inward: Vec3) {
    let c = lay.heel();
    let u = lay.across;
    let (e, end, half) = if inward.x < 0. {
        (
            c - u * 0.035,
            wall + inward * 0.008 - Vec3::Z * 0.006,
            0.0038,
        )
    } else {
        (c - u * 0.031, wall + inward * 0.008, 0.005)
    };
    metal.tube(c - u * 0.033, c + u * 0.033, 0.0036, 0.0036, 16);
    let arm = (end - e) * 0.5;
    let cross = arm.cross(Y).normalize();
    metal.casting(e + arm, arm, cross * half, Y * 0.006, 0.003);
    for sign in [-1., 1.] {
        let a = u * sign;
        let p = c + a * 0.031;
        metal.tube(p - a * 0.002, p + a * 0.002, 0.006, 0.006, 18);
        let lug = p + lay.face * 0.006;
        metal.casting(
            lug,
            lay.face * 0.012,
            lay.forward * 0.006,
            a * 0.0018,
            0.0045,
        );
        metal.screw(p + a * 0.0018, a, 0.0038, sign);
    }
    let top = c + lay.face * 0.017;
    metal.tube(top - u * 0.032, top + u * 0.032, 0.0038, 0.0038, 20);
}
