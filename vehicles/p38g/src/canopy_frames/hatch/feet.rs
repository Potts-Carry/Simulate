//! Aft corners of the hinged hood. On the right of USAAF 53021AC
//! the lower edge turns twice below the glass. The two runs along
//! the back arc measure about 70 mm each. The plate under the rail,
//! screw pattern and port side are inferred from the reverse views.

mod hinge;

use super::{HATCH_RAIL_A, MeshBuilder, Vec3, bow_section, span};
use crate::canopy::HATCH_STEPS;
use crate::gondola::canopy_point;

struct Section {
    point: Vec3,
    forward: Vec3,
    out: Vec3,
    s: f32,
}

impl Section {
    fn at(&self, d: f32, h: f32) -> Vec3 {
        self.point + (self.forward * d + self.out * h) * 0.001
    }
    fn row<const N: usize>(&self, points: [(f32, f32); N]) -> Vec<Vec3> {
        points.map(|(d, h)| self.at(d, h)).to_vec()
    }
    fn between(&self, next: &Self, s: f32) -> Self {
        let t = (s - self.s) / (next.s - self.s);
        Self {
            point: self.point.lerp(next.point, t),
            forward: self.forward.lerp(next.forward, t),
            out: self.out.lerp(next.out, t).normalize_or(self.out),
            s,
        }
    }
}

fn section(path: &[Section], s: f32) -> Option<Section> {
    let [a, b] = path
        .array_windows::<2>()
        .find(|[a, b]| (a.s..=b.s).contains(&s))?;
    Some(a.between(b, s))
}

// Run forward on a chord, just as the triangulated roof does. The
// distance is measured from the rail even where the pitch changes.
fn half(hinge: Vec3, aft: f32, side: f32) -> Vec<Section> {
    let next = span(aft + 0.25, aft)
        .filter(|&y| y > aft)
        .last()
        .unwrap_or(aft + 0.079);
    let mut previous = canopy_point(aft, side * HATCH_RAIL_A);
    let mut s = 0.;
    (0..=HATCH_STEPS / 2)
        .map(|i| {
            let a = side * HATCH_RAIL_A * (1. - 2. * i as f32 / HATCH_STEPS as f32);
            let (p, _, n) = bow_section(aft, a);
            s += previous.distance(p) * 1000.;
            previous = p;
            Section {
                point: p - hinge,
                forward: (canopy_point(next, a) - p) / (next - aft),
                out: -n,
                s,
            }
        })
        .collect()
}

fn strap(row: &Section) -> Vec<Vec3> {
    row.row([
        (-8.3, 1.63),
        (-8.3, -1.1),
        (-7.45, -1.84),
        (-1., -1.84),
        (-0.38, 0.45),
        (9.6, 0.45),
        (10.2, 0.94),
        (10.2, 1.68),
        (9.7, 2.31),
        (8.7, 2.47),
        (-7.61, 2.47),
    ])
}

fn reach(s: f32) -> f32 {
    if s < 17. {
        75.5 - 0.13 * s
    } else if s < 69. {
        73.29 - 0.34 * (s - 17.)
    } else if s < 80. {
        55.61 - 1.12 * (s - 69.)
    } else if s < 140. {
        43.29 - 0.635 * (s - 80.)
    } else {
        5.19 - 0.58 * (s - 140.)
    }
}

fn gusset(skin: &mut MeshBuilder, path: &[Section]) {
    let mut rows = Vec::new();
    for s in [
        0., 7., 15., 22., 30., 39., 48., 57., 64., 69., 73., 76., 80., 85., 91., 98., 105., 114.,
        121., 130., 136., 140., 143.,
    ] {
        let Some(k) = section(path, s) else { continue };
        let d = reach(s);
        // The plate laps the rolled strip and returns at its free edge.
        rows.push(k.row([
            (-7., 3.28),
            (-7., 2.48),
            (-6.4, 2.37),
            (d - 1., 2.37),
            (d - 0.55, 2.5),
            (d, 3.05),
            (d, 3.63),
            (d - 0.52, 4.08),
            (-6.3, 4.08),
        ]));
    }
    skin.folded_channel(&rows);
}

fn lip(skin: &mut MeshBuilder, path: &[Section]) {
    let rows = [
        71., 72., 73., 80., 88., 96., 106., 116., 126., 135., 137., 138.,
    ]
    .into_iter()
    .filter_map(|s| section(path, s))
    .map(|k| {
        let back = -20.5 + 3. * (1. - ((k.s - 71.).min(138. - k.s) / 3.).clamp(0., 1.)).powi(2);
        k.row([
            (back, 6.4),
            (back + 0.48, 5.8),
            (-12., 5.8),
            (-7., 4.01),
            (-2.6, 4.01),
            (-2.1, 4.47),
            (-2.1, 5.08),
            (-2.7, 5.61),
            (-6.5, 5.61),
            (-12., 7.45),
            (back + 0.7, 7.45),
            (back, 6.91),
        ])
    })
    .collect::<Vec<_>>();
    skin.folded_channel(&rows);
}

fn heads(screws: &mut MeshBuilder, path: &[Section]) {
    for (s, d, h) in [
        (16., 65., 4.),
        (51., 53., 4.),
        (72., 41., 4.),
        (15., -1., 4.),
        (48., -1., 4.),
        (92., 13., 4.),
        (132., 0., 4.),
        (85., -15., 7.38),
        (122., -15., 7.38),
        (165., 1., 2.36),
        (216., 1., 2.36),
    ] {
        if let Some(k) = section(path, s) {
            let n = k
                .out
                .reject_from_normalized(k.forward.normalize())
                .normalize_or(k.out);
            screws.screw(k.at(d, h), n, 0.00308, s * 0.084);
        }
    }
}

pub(super) fn build(skin: &mut MeshBuilder, screws: &mut MeshBuilder, hinge: Vec3, aft: f32) {
    let left = half(hinge, aft, -1.);
    let right = half(hinge, aft, 1.);
    let rows = left
        .iter()
        .chain(right.iter().rev().skip(1))
        .map(strap)
        .collect::<Vec<_>>();
    skin.folded_channel(&rows);
    for (side, sign) in [(&left, -1.), (&right, 1.)] {
        hinge::build(skin, screws, side, sign);
        gusset(skin, side);
        lip(skin, side);
        heads(screws, side);
    }
}
