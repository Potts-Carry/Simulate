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

    // A nominal inch-wide formed cover. The free edge stands proud
    // over the straight post, then runs into the side-light guide.
    fn cover(&self) -> [(f32, f32); 2] {
        let x = self.base.x.abs() * 1000.;
        let ease = |lo: f32, hi: f32| {
            let u: f32 = ((x - lo) / (hi - lo)).clamp(0., 1.);
            u * u * (3. - 2. * u)
        };
        let shoulder = ease(183., 268.) * (1. - ease(272., 308.));
        let knee = ease(264., 336.) * (1. - ease(331., 398.));
        let y = 13.6 + 3.7 * shoulder - 5. * knee;
        let front = 1.3 - 0.8 * shoulder + 1.35 * knee;
        let back = -2.3 + 1.55 * shoulder - 0.6 * knee;
        [(y - 25.4, back), (y, front)]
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

fn path(y: f32) -> Vec<Section> {
    (0..=FULL_BOW_STEPS)
        .map(|i| {
            let a = FRAC_PI_2 * (2. * i as f32 / FULL_BOW_STEPS as f32 - 1.);
            Section::new(y, a)
        })
        .collect()
}

pub(crate) fn strap(mesh: &mut MeshBuilder, y: f32) {
    sweep(mesh, &path(y), |s| {
        let [(a, h), (b, k)] = s.cover();
        [
            (a, h + 2.3),
            (a, h + 0.6),
            (a + 0.55, h + 0.08),
            (a + 2., h + 0.08),
            (b - 1.7, k - 0.2),
            (b - 0.6, k),
            (b, k + 0.6),
            (b, k + 2.3),
            (b - 0.5, k + 2.85),
            (a + 0.5, h + 2.85),
        ]
    });
}

fn extrusion(mesh: &mut MeshBuilder, path: &[Section]) {
    sweep(mesh, path, |s| {
        let [(a, h), (b, k)] = s.cover();
        [
            (-15., 10.5),
            (a + 0.4, h + 3.55),
            (b - 0.4, k + 3.55),
            (15., 10.5),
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

fn bedding(path: &[Section]) -> P38MeshPrim {
    let mut strip = MeshBuilder::new();
    sweep(&mut strip, path, |s| {
        let [(a, h), (b, k)] = s.cover();
        [
            (a - 0.32, h + 3.15),
            (a + 0.12, h + 2.54),
            (b + 0.52, k + 2.54),
            (b + 1., k + 3.22),
            (b + 0.96, k + 4.82),
            (b - 0.62, k + 5.36),
            (a + 0.18, h + 5.04),
        ]
    });
    fixed(
        "/P38g/Canopy/ForwardBow/Weatherstrip",
        P38PartRole::CabinExterior,
        mat([0.024, 0.023, 0.019], 0., 0.66),
        strip,
    )
}

fn head(s: &Section) -> (Vec3, Vec3) {
    let [(a, h), (b, k)] = s.cover();
    let normal = (Vec3::Y * (k - h) - s.inward * (b - a)).normalize_or(Vec3::Z);
    (s.at(0.5 * (a + b), 0.5 * (h + k) - 0.03), normal)
}

// Space the heads along the curved strip, without compressing the
// spacing at the crown where the glazing vertices are closer.
fn fixings(path: &[Section]) -> P38MeshPrim {
    let mut screws = MeshBuilder::new();
    for side in [-1., 1.] {
        let mut pitch = 0.0254;
        for pair in path.windows(2) {
            let [p, q] = pair else { continue };
            if p.base.x < 0. {
                continue;
            }
            let (a, n) = head(p);
            let (b, m) = head(q);
            let len = a.distance(b);
            if pitch < len {
                let scale = Vec3::new(side, 1., 1.);
                let centre = a.lerp(b, pitch / len) * scale;
                let normal = n.lerp(m, pitch / len).normalize_or(n) * scale;
                if (centre.x.abs() - 0.228).abs() > 0.019 {
                    screws.screw(centre, normal, 0.00355, 161. * centre.z);
                }
                pitch += 0.0508;
            }
            pitch -= len;
        }
    }
    fixed(
        "/P38g/Canopy/ForwardBow/Heads",
        P38PartRole::CabinExterior,
        mat([0.246, 0.249, 0.217], 0.79, 0.31),
        screws,
    )
}

pub(super) fn fit(mesh: &mut MeshBuilder, y: f32) -> [P38MeshPrim; 4] {
    let path = path(y);
    extrusion(mesh, &path);
    let [seal, bead] = return_strip(&path);
    [seal, bead, bedding(&path), fixings(&path)]
}
