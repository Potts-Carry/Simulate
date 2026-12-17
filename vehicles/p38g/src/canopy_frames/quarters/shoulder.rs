//! Formed corners of the two windscreen retainers. The restored
//! [P-38F](https://www.lewisairlegends.com/air-legends-foundation/p-38f-lightning-glacier-girl)
//! shows a broader fillet on the centre light and a shorter one on the
//! quarter light. The radii and screw offsets are estimates.

use super::{Frame, MeshBuilder, Vec3, canopy_point, post_angle};
use crate::drawing::WINDSCREEN_TOP_FRAME_FS_IN;
use crate::mesh::Inside;
use std::f32::consts::FRAC_PI_2;

// Keep the straight run on the surveyed post. At the top end the
// widening flange lies across the bow, whose tangent turns sharply
// within a few centimetres of the glazing corner.
const START: f32 = 0.010;
const CENTRE_R: f32 = 0.053;
const SIDE_R: f32 = 0.034;
const COUNT: usize = 24;
const JOIN: usize = 9;

struct Root<'a> {
    head: &'a Frame,
    join: &'a Frame,
    side: f32,
}

fn flare(distance: f32, radius: f32) -> f32 {
    let u = (1. - distance / radius).max(0.);
    radius * (1. - (1. - u * u).sqrt())
}

impl Root<'_> {
    fn fit(&self, station: f32, width: f32, height: f32) -> Vec3 {
        let flat = self.head.at(width, height);
        let heel = self.join.at(width, height);
        let cut = START / (self.join.centre.y - self.head.centre.y);
        let t = cut + (1. - cut) * station;
        let straight = flat.lerp(heel, t);
        let y = self.head.centre.y + START;
        let top = post_angle(WINDSCREEN_TOP_FRAME_FS_IN) * self.side;
        let point = |a| canopy_point(y, a);
        let slope = |a| (point(a + 0.001) - point(a - 0.001)) * 500.;
        let initial = top + width / slope(top).length();
        let a = top + width / slope((initial + top) * 0.5).length();
        let outward = slope(a).cross(Vec3::Y).normalize_or(Vec3::Z);
        let toe = point(a) + outward * height;
        let blend = (1. - station).powi(2) * (1. + 2. * station);
        straight + (toe - flat.lerp(heel, cut)) * blend
    }

    fn section(&self, station: f32, pad: f32) -> (Vec<Vec3>, Vec<Vec3>) {
        let distance = (self.head.centre.distance(self.join.centre) - START) * station;
        let width = |r| 0.016 + pad + flare(distance, r);
        let lo = -width(if self.side > 0. { CENTRE_R } else { SIDE_R });
        let hi = width(if self.side > 0. { SIDE_R } else { CENTRE_R });
        let h = if pad == 0. { 0.0065 } else { 0.0036 };
        let foot = if pad == 0. { 0.0032 } else { -0.003 };
        (0..=18)
            .map(|i| {
                let w = (i as f32 - 1.) / 16.;
                let (x, z) = match i {
                    0 => (lo, h - 0.0018),
                    18 => (hi, h - 0.0018),
                    _ => (
                        lo + 0.0012 + w * (hi - lo - 0.0024),
                        h - 0.0004 * (2. * w - 1.).abs(),
                    ),
                };
                (self.fit(station, x, z), self.fit(station, x, foot))
            })
            .unzip()
    }

    // Neither skin of this shallow stamping is planar. A fan to
    // the centre of a concave section can point back through it.
    fn sheet(&self, mesh: &mut MeshBuilder, pad: f32, path: &[Frame]) {
        let (mut top, mut bottom): (Vec<_>, Vec<_>) = (0..=COUNT)
            .map(|i| {
                let t = 1. - (FRAC_PI_2 * i as f32 / COUNT as f32).cos();
                self.section(t, pad)
            })
            .unzip();
        let (plain, lining) = self.section(1., pad);
        // The run from the shoulder to the sill is straight.
        if let Some(frame) = path.last() {
            let along = frame.centre - self.join.centre;
            top.push(plain.iter().map(|p| *p + along).collect());
            bottom.push(lining.iter().map(|p| *p + along).collect());
        }
        let c = self.head.centre;
        mesh.loft_open(&top, Inside::Point(c - self.head.out * 0.25));
        mesh.loft_open(&bottom, Inside::Point(c + self.head.out * 0.25));
        for end in [0, 18] {
            let edge = top
                .iter()
                .zip(&bottom)
                .filter_map(|(a, b)| Some(vec![*a.get(end)?, *b.get(end)?]))
                .collect::<Vec<_>>();
            mesh.loft_open(&edge, Inside::Point(c));
        }
        for (i, base) in [(0, self.join.centre), (top.len().saturating_sub(1), c)] {
            if let (Some(a), Some(b)) = (top.get(i), bottom.get(i)) {
                mesh.loft_open(&[a.clone(), b.clone()], Inside::Point(base));
            }
        }
    }
}

pub(super) fn post(
    outer: &mut MeshBuilder,
    seal: &mut MeshBuilder,
    screws: &mut MeshBuilder,
    path: &[Frame],
    side: f32,
) {
    let (Some(head), Some(join)) = (path.first(), path.get(JOIN)) else {
        return;
    };
    let root = Root { head, join, side };
    root.sheet(outer, 0., path);
    root.sheet(seal, 0.002, path);
    for (t, x) in [(0.16, -0.021), (0.48, 0.), (0.11, 0.018), (0.88, 0.)] {
        let p = root.fit(t, x * side, 0.00625);
        let n = (p - root.fit(t, x * side, 0.)).normalize_or(head.out);
        screws.screw(p, n, 0.0032, side * (0.42 + t * 4.));
    }
}
