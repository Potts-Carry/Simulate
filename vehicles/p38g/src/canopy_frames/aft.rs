//! Fixed cover at the hatch hinge. The rolled edge below the side
//! rail and the round-ended upper overlap are visible in the F port
//! close-up and Youngerman's starboard pair at
//! <https://www.tapatalk.com/groups/hyperscale/p-38j-antenna-wire-attachment-t508454.html>.
//! Intervals along the straight post and upper arch suggest 2 and
//! 1½ inches respectively. Section and end details are estimates.

use super::bow_section;
use crate::canopy::{FULL_BOW_STEPS, HATCH_RAIL_A, SIDE_STEPS, span};
use crate::drawing::{HATCH_AFT_FRAME_FS_IN, INCH_M, fs_to_y};
use crate::gondola::canopy_point;
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use glam::Vec3;
use std::f32::consts::FRAC_PI_2;

struct Section {
    p: Vec3,
    out: Vec3,
    along: Vec3,
    length: f32,
}

impl Section {
    // Forward along Y and height above the surface in mm. The fixed
    // pane follows a chord to the next fuselage section. At the foot
    // the taper would otherwise bring its edge through the strip.
    fn at(&self, d: f32, h: f32) -> Vec3 {
        self.p + (self.along * d + self.out * h) * 0.001
    }

    fn cover(&self) -> [(f32, f32); 12] {
        let u = ((self.length - 0.342) / 0.075).clamp(0., 1.);
        let front = 12.45 + 4.8 * u * u * (3. - 2. * u);
        let flare = (1. - self.length / 0.067).max(0.);
        let tail = -13.2 - 14.4 * flare * flare;
        [
            (tail, 1.7),
            (tail + 0.25, 1.15),
            (tail + 0.75, 0.9),
            (0.45, 0.9),
            (1.18, -0.6),
            (front - 0.6, -0.6),
            (front, 0.05),
            (front, 2.13),
            (front - 0.51, 2.68),
            (front - 2., 2.76),
            (tail + 1.33, 2.76),
            (tail + 0.37, 2.45),
        ]
    }

    fn weatherstrip(&self) -> [(f32, f32); 8] {
        let tail = self.cover().first().map_or(-13., |p| p.0);
        [
            (tail - 0.75, 0.46),
            (tail - 0.49, 0.12),
            (tail + 0.12, -0.18),
            (0.24, -0.18),
            (0.47, 0.92),
            (tail + 0.47, 1.15),
            (tail - 0.29, 1.09),
            (tail - 0.75, 0.89),
        ]
    }
}

fn sections() -> Vec<Section> {
    let y = fs_to_y(HATCH_AFT_FRAME_FS_IN);
    let next = span(y, y - 0.25).nth(1).unwrap_or(y - 0.25);
    let mut previous = canopy_point(y, FRAC_PI_2);
    let mut length = 0.;
    (0..=FULL_BOW_STEPS / 2)
        .map(|i| {
            let a = FRAC_PI_2 * (1. - 2. * i as f32 / FULL_BOW_STEPS as f32);
            let (p, _, n) = bow_section(y, a);
            length += previous.distance(p);
            previous = p;
            Section {
                p,
                out: -n,
                along: (p - canopy_point(next, a)) / (y - next),
                length,
            }
        })
        .collect()
}

fn halves<const N: usize>(
    mesh: &mut MeshBuilder,
    sections: &[Section],
    profile: impl Fn(&Section) -> [(f32, f32); N],
) {
    let ring = |s: &Section, sign: f32| {
        let scale = Vec3::new(sign, 1., 1.);
        profile(s).map(|(d, h)| s.at(d, h) * scale).to_vec()
    };
    let rows = sections
        .iter()
        .map(|s| ring(s, -1.))
        .chain(sections.iter().rev().skip(1).map(|s| ring(s, 1.)))
        .collect::<Vec<_>>();
    mesh.folded_channel(&rows);
}

// The outer lip turns up at the bottom of the sliding guide.
// The toe and the relief by the corner must track the guide's taper.
fn shoe(mesh: &mut MeshBuilder, side: f32) {
    let y = fs_to_y(HATCH_AFT_FRAME_FS_IN);
    let rows = (0..=24)
        .map(|i| {
            let a =
                side * (HATCH_RAIL_A - 0.007 + (FRAC_PI_2 - HATCH_RAIL_A + 0.007) * i as f32 / 24.);
            let t = ((i as f32 - 1.) / 3.).clamp(0., 1.);
            let edge = 19. + 7. * t * t * (3. - 2. * t);
            [
                (10., 2.24),
                (11.4, 2.02),
                (13.25, 5.94),
                (edge - 0.47, 5.72),
                (edge, 5.93),
                (edge, 6.38),
                (edge - 0.85, 7.02),
                (13.17, 7.02),
                (12.37, 6.54),
                (10., 3.3),
            ]
            .map(|(d, h)| {
                let (p, _, n) = bow_section(y + 0.001 * d, a);
                p - n * (0.001 * h)
            })
            .to_vec()
        })
        .collect::<Vec<_>>();
    mesh.folded_channel(&rows);
}

fn shoulder(mesh: &mut MeshBuilder, sections: &[Section], side: f32) {
    let mut rows = Vec::new();
    for s in sections
        .iter()
        .skip(SIDE_STEPS)
        .take_while(|s| s.p.x > 0.094)
    {
        let edge = if rows.is_empty() { 3.15 } else { 0. };
        let l = -12.55 + edge;
        let r = 17.98 - edge;
        let scale = Vec3::new(side, 1., 1.);
        rows.push(
            [
                (l, 3.32),
                (l + 0.71, 2.67),
                (r - 0.9, 2.67),
                (r, 3.17),
                (r, 4.02),
                (r - 0.5, 4.67),
                (l + 0.75, 4.67),
                (l, 4.12),
            ]
            .map(|(d, h)| s.at(d, h) * scale)
            .to_vec(),
        );
    }
    mesh.folded_channel(&rows);
}

pub(crate) fn cover(mesh: &mut MeshBuilder) {
    let path = sections();
    halves(mesh, &path, Section::cover);
    for side in [-1., 1.] {
        shoe(mesh, side);
        shoulder(mesh, &path, side);
    }
}

fn stud(heads: &mut MeshBuilder, path: &[Section], arc: f32, top: bool) {
    let Some([s, t]) = path
        .array_windows::<2>()
        .find(|[a, b]| (a.length..b.length).contains(&arc))
    else {
        return;
    };
    let f = (arc - s.length) / (t.length - s.length);
    let centre = |section: &Section| {
        if top {
            section.at(0.3, 4.58)
        } else {
            section.at(0., 2.68)
        }
    };
    let n = s.out.lerp(t.out, f).normalize_or(Vec3::Z);
    let tangent = s.along.lerp(t.along, f).normalize_or(Vec3::Y);
    let n = (n - tangent * n.dot(tangent)).normalize_or(n);
    let p = centre(s).lerp(centre(t), f);
    for side in [-1., 1.] {
        let scale = Vec3::new(side, 1., 1.);
        heads.screw(p * scale, n * scale, 0.00362, 129. * side * arc);
    }
}

pub(super) fn fittings() -> [P38MeshPrim; 2] {
    let path = sections();
    let mut seal = MeshBuilder::new();
    halves(&mut seal, &path, Section::weatherstrip);
    let mut heads = MeshBuilder::new();
    for side in [-1., 1.] {
        bearings(&mut heads, &path, side);
    }
    for i in 0..7 {
        stud(&mut heads, &path, (1.56 + 2. * i as f32) * INCH_M, false);
    }
    for i in 0..7 {
        stud(&mut heads, &path, (16. + 1.5 * i as f32) * INCH_M, true);
    }
    let role = P38PartRole::CabinExterior;
    [
        fixed(
            "/P38g/Canopy/AftBow/Weatherstrip",
            role,
            mat([0.038, 0.029, 0.021], 0.03, 0.61),
            seal,
        ),
        fixed(
            "/P38g/Canopy/AftBow/Heads",
            role,
            mat([0.14, 0.124, 0.097], 0.71, 0.366),
            heads,
        ),
    ]
}

// The hinge ears stand on a tapered cover. Refer the underside
// of each foot to the actual chord on the cover, not to pin height.
fn socket(path: &[Section], x: f32, d: f32) -> Option<Vec3> {
    let [l, r] = path
        .array_windows::<2>()
        .find(|[l, r]| l.at(d, 2.76).x >= x && r.at(d, 2.76).x <= x)?;
    let (p, q) = (l.at(d, 2.76), r.at(d, 2.76));
    Some(p.lerp(q, (p.x - x) / (p.x - q.x)))
}

fn pedestal(path: &[Section], centre: Vec3, offset: f32) -> Option<Vec<Vec3>> {
    let x = centre.x.abs() + offset * 0.001;
    let side = Vec3::new(centre.x.signum(), 1., 1.);
    let pin = centre + Vec3::X * (x * side.x - centre.x);
    let end = 0.47 * (offset.abs() - 4.).max(0.);
    let bottom = |d, h| Some(socket(path, x, d)? * side + Vec3::Z * (h * 0.001));
    let top = |d, h| pin + Vec3::new(0., d, h) * 0.001;
    Some(vec![
        bottom(-10., 0.73)?,
        bottom(-9.5, -0.34)?,
        bottom(9.5, -0.34)?,
        bottom(10., 0.73)?,
        bottom(9.4, 2.52 - end)?,
        bottom(6., 3.63 - end)?,
        top(4.4 - end, -6.8),
        top(3.7 - end, -3.8),
        top(-3.7 + end, -3.8),
        top(-4.4 + end, -6.8),
        bottom(-6., 3.63 - end)?,
        bottom(-9.4, 2.52 - end)?,
    ])
}

fn bearings(mesh: &mut MeshBuilder, path: &[Section], side: f32) {
    let axis = Vec3::X * side;
    let centre = crate::canopy::hatch_hinge() + axis * super::hatch::PIN_OFFSET;
    for s in [-1., 1.] {
        let pin = centre + axis * (0.016 * s);
        let rows = [-5., -4., 0., 4., 5.]
            .into_iter()
            .filter_map(|x| pedestal(path, pin, x))
            .collect::<Vec<_>>();
        mesh.folded_channel(&rows);
        let end = pin + axis * s * 0.005;
        mesh.tube(pin - axis * s * 0.005, end, 0.008, 0.008, 28);
        mesh.tube(
            end - axis * s * 0.00035,
            end + axis * s * 0.0013,
            0.0064,
            0.00595,
            24,
        );
        mesh.screw(end + axis * s * 0.00126, axis * s, 0.00442, s * 0.31);
    }
}
