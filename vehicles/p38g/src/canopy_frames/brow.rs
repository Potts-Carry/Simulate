//! Padded upper rail, with sewn edge and clamp feet. The fasteners below
//! the roll can be paired in the two wing negatives. The cover, backing
//! channel and screws form an assembly separate from the fixed crown.

use glam::Vec3;
use std::f32::consts::TAU;

use super::bow_section;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat};

const CENTRE: Vec3 = Vec3::new(-0.002, 0.259, 0.889);
const LENGTH: f32 = 0.136;
const R: f32 = 0.026;

fn pad() -> MeshBuilder {
    let mut leather = MeshBuilder::new();
    let section = [
        (-LENGTH - 0.002, 0.006),
        (-LENGTH - 0.001, 0.017),
        (-LENGTH, 0.022),
        (-0.135, 0.023),
        (-0.132, 0.025),
        (-0.128, R),
        (-0.123, R),
        (-0.119, R - 0.0006),
        (-0.115, R),
        (-0.076, R + 0.0004),
        (0., R + 0.001),
        (0.076, R + 0.0004),
        (0.115, R),
        (0.119, R - 0.0006),
        (0.123, R),
        (0.128, R),
        (0.132, 0.025),
        (0.135, 0.023),
        (LENGTH, 0.022),
        (LENGTH + 0.001, 0.017),
        (LENGTH + 0.002, 0.006),
    ];
    let rings: Vec<_> = section
        .into_iter()
        .map(|(x, r)| {
            (0..40)
                .map(|i| {
                    let (s, c) = (i as f32 * TAU / 40.).sin_cos();
                    CENTRE + Vec3::new(x, r * c, r * s * 0.966)
                })
                .collect()
        })
        .collect();
    leather.loft(&rings, true, Inside::Axis);
    let seam = CENTRE - Vec3::new(0., 0.020, 0.016);
    leather.conduit(
        &[
            seam - Vec3::X * 0.128,
            seam - Vec3::Z * 0.001,
            seam + Vec3::X * 0.128,
        ],
        0.0011,
        10,
    );
    for sign in [-1., 1.] {
        let x = Vec3::X * sign;
        let end = CENTRE + x * LENGTH;
        leather.revolve(
            end,
            x,
            &[
                [-0.010, R - 0.001],
                [-0.010, R],
                [-0.008, R + 0.0008],
                [-0.006, R],
                [-0.006, R - 0.001],
                [-0.010, R - 0.001],
            ],
            40,
        );
    }
    leather
}

fn mounts(y: f32) -> MeshBuilder {
    let mut frame = MeshBuilder::new();
    let beam = Vec3::new(-0.002, 0.261, 0.855);
    frame.casting(
        beam,
        Vec3::X * 0.122,
        Vec3::Y * 0.016,
        Vec3::Z * 0.003,
        0.004,
    );
    // The folded return and the pad sit on the same mounting bar.
    frame.casting(
        beam + Vec3::Z * 0.004,
        Vec3::X * 0.123,
        Vec3::Y * 0.012,
        Vec3::Z * 0.003,
        0.002,
    );
    for side in [-1., 1.] {
        let foot = beam + Vec3::X * side * 0.116;
        let anchor = bow_section(y, side * 0.48).0 - Vec3::Z * 0.019;
        let neck = Vec3::new(side * 0.116, 0.300, 0.872);
        let section = fair_curve(&[foot, foot + Vec3::Y * 0.020, neck, anchor], 6);
        let rings: Vec<_> = section
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let before = section.get(i.saturating_sub(1)).copied().unwrap_or(foot);
                let after = section.get(i.wrapping_add(1)).copied().unwrap_or(anchor);
                let t = (after - before).normalize_or(Vec3::Z);
                let up = t.cross(Vec3::X).normalize_or(Vec3::Y) * 0.003;
                let u = t.cross(up).normalize_or(Vec3::X) * 0.011;
                vec![p - u - up, p + u - up, p + u + up, p - u + up]
            })
            .collect();
        frame.loft(&rings, true, Inside::Axis);
        let pin = foot - Vec3::Y * 0.011;
        frame.tube(
            pin - Vec3::Z * 0.004,
            pin + Vec3::Z * 0.010,
            0.008,
            0.008,
            22,
        );
        frame.tube(
            pin - Vec3::Z * 0.008,
            pin - Vec3::Z * 0.004,
            0.006,
            0.006,
            6,
        );
        frame.screw(pin - Vec3::Y * 0.008, Vec3::NEG_Y, 0.005, side * 0.42);
        frame.screw(anchor - Vec3::Y * 0.005, Vec3::NEG_Y, 0.0043, side * 0.71);
    }
    frame
}

pub(super) fn prims(y: f32) -> [P38MeshPrim; 2] {
    let role = P38PartRole::CabinInterior;
    [
        fixed(
            "/P38g/Canopy/BrowPad",
            role,
            mat([0.27, 0.209, 0.139], 0., 0.54),
            pad(),
        ),
        fixed(
            "/P38g/Canopy/BrowPadMounts",
            role,
            mat([0.34, 0.32, 0.29], 0.69, 0.37),
            mounts(y),
        ),
    ]
}
