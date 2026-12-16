//! The fixed bow at STA 126.2. In the two wing exposures the near
//! painted lip and the opposite bright edge are different silhouettes.
//! Z-4986 also resolves the dark reveal between them. Depths below are
//! estimates in the transverse normal section, measured in millimetres.

use super::bow_section;
use crate::canopy::FULL_BOW_STEPS;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use glam::Vec3;
use std::f32::consts::FRAC_PI_2;

struct Section {
    base: Vec3,
    inward: Vec3,
    leg: f32,
}

impl Section {
    fn new(y: f32, a: f32) -> Self {
        let (base, _, inward) = bow_section(y, a);
        let t = ((base.x.abs() - 0.26) / 0.077).clamp(0., 1.);
        Self {
            base,
            inward,
            leg: t * t * (3. - 2. * t),
        }
    }

    fn at(&self, forward: f32, depth: f32) -> Vec3 {
        self.base + (Vec3::Y * forward + self.inward * depth) * 0.001
    }

    fn face(&self) -> (f32, f32) {
        (12.4 + 2. * self.leg, 29.2 + 2.5 * self.leg)
    }

    fn bead(&self) -> (f32, f32) {
        (21.5 - 4. * self.leg, 38. - 2.6 * self.leg)
    }
}

fn sweep<const N: usize>(
    mesh: &mut MeshBuilder,
    path: &[Section],
    row: impl Fn(&Section) -> [(f32, f32); N],
) {
    let rows = path
        .iter()
        .map(|section| row(section).map(|(y, d)| section.at(y, d)).to_vec())
        .collect::<Vec<_>>();
    mesh.loft(&rows, true, Inside::Axis);
}

fn extrusion(mesh: &mut MeshBuilder, path: &[Section]) {
    sweep(mesh, path, |_| {
        [
            (-15., 2.15),
            (-13.5, 0.66),
            (13.5, 0.66),
            (15., 2.15),
            (15., 15.7),
            (13.5, 17.8),
            (-13.5, 17.8),
            (-15., 15.7),
        ]
    });
    sweep(mesh, path, |s| {
        let (_, d) = s.face();
        [(-7.3, 17.6), (8., 17.6), (8., d - 3.0), (-7.3, d - 3.0)]
    });
    sweep(mesh, path, |s| {
        let (w, d) = s.face();
        [
            (-w, d - 2.6),
            (-w + 0.7, d - 3.4),
            (12., d - 3.4),
            (12.5, d - 2.8),
            (12.5, d - 0.6),
            (11.9, d),
            (-w + 0.8, d),
            (-w, d - 0.7),
        ]
    });
}

// The rolled forward edge is visible past the painted flange in the
// frontal view. Keep the dark strip in the recess, below the roll.
fn return_strip(path: &[Section]) -> [P38MeshPrim; 2] {
    let mut rubber = MeshBuilder::new();
    let mut rim = MeshBuilder::new();
    sweep(&mut rubber, path, |s| {
        let (_, d) = s.face();
        let (y, h) = s.bead();
        [
            (10., d - 3.1),
            (y + 0.3, h - 5.3),
            (y - 1.1, h - 2.1),
            (y - 2.6, h - 2.1),
            (10., d - 0.6),
        ]
    });
    sweep(&mut rim, path, |s| {
        let (y, d) = s.bead();
        [
            (y - 2.9, d - 3.5),
            (y + 0.4, d - 4.4),
            (y + 1.2, d - 3.7),
            (y + 1.2, d - 1.7),
            (y + 0.85, d - 0.55),
            (y, d),
            (y - 1.25, d),
            (y - 2.5, d - 0.55),
            (y - 2.9, d - 1.6),
        ]
    });
    [
        fixed(
            "/P38g/Canopy/ForwardBow/Reveal",
            P38PartRole::CabinInterior,
            mat([0.018, 0.017, 0.015], 0., 0.64),
            rubber,
        ),
        fixed(
            "/P38g/Canopy/ForwardBow/Bead",
            P38PartRole::CabinInterior,
            mat([0.36, 0.35, 0.33], 0.69, 0.33),
            rim,
        ),
    ]
}

pub(super) fn fit(mesh: &mut MeshBuilder, y: f32) -> [P38MeshPrim; 2] {
    let path = (0..=FULL_BOW_STEPS)
        .map(|i| {
            let a = FRAC_PI_2 * (2. * i as f32 / FULL_BOW_STEPS as f32 - 1.);
            Section::new(y, a)
        })
        .collect::<Vec<_>>();
    extrusion(mesh, &path);
    return_strip(&path)
}
