//! The web follows the crossbars without rotating its width into the
//! direction of travel. A radial fold clears each pin. The sag and
//! the seam behind the visible free end are inferred.

use super::{Inside, Lay, MeshBuilder, PI, Vec3};
use std::f32::consts::TAU;

const RADIUS: f32 = 0.0056;
const HALF: f32 = 0.0254;
const THICKNESS: f32 = 0.0013;

struct Row {
    p: Vec3,
    normal: Vec3,
}

impl Lay {
    fn span(&self, t: f32, sign: f32) -> Row {
        let k = t * t * (3. - 2. * t);
        let curvature = self.sag - sign * 0.00305;
        let z = self.drop * k + sign * RADIUS + curvature * (t * PI).sin().powi(2);
        let dz = self.drop * 6. * t * (1. - t) + curvature * PI * (t * TAU).sin();
        Row {
            p: self.ring - self.forward * (t * self.run) + self.face * z,
            normal: (self.face * self.run + self.forward * dz).normalize() * sign,
        }
    }

    fn bend(&self, t: f32, sign: f32) -> Row {
        let (s, c) = (t * PI).sin_cos();
        let normal = (self.forward * s + self.face * c) * sign;
        let centre = if sign > 0. { self.ring } else { self.heel() };
        Row {
            p: centre + normal * RADIUS,
            normal,
        }
    }

    fn route(&self) -> Vec<Row> {
        const RUN: u32 = 24;
        const BEND: u32 = 14;
        let mut rows = Vec::new();
        for sign in [1., -1.] {
            for j in 0..RUN {
                let t = j as f32 / RUN as f32;
                rows.push(self.span(if sign > 0. { 1. - t } else { t }, sign));
            }
            for j in 0..BEND {
                rows.push(self.bend(j as f32 / BEND as f32, sign));
            }
        }
        rows.push(self.span(1., 1.));
        rows
    }
}

pub(super) fn looped(lay: &Lay, cloth: &mut MeshBuilder, seam: &mut MeshBuilder) {
    let rows = lay.route();
    let w = lay.across * HALF;
    let rings: Vec<_> = rows
        .iter()
        .map(|row| {
            let z = row.normal * THICKNESS;
            [
                (1., 0.),
                (0.986, 0.72),
                (0.956, 1.),
                (0., 1.12),
                (-0.956, 1.),
                (-0.986, 0.72),
                (-1., 0.),
                (-0.986, -0.72),
                (-0.956, -1.),
                (0., -1.12),
                (0.956, -1.),
                (0.986, -0.72),
            ]
            .map(|(x, y)| row.p + w * x + z * y)
            .to_vec()
        })
        .collect();
    cloth.loft(&rings, false, Inside::Axis);
    for side in [-1., 1.] {
        let seam_spine: Vec<_> = rows
            .iter()
            .map(|row| {
                let at = row.p + w * (0.94 * side) + row.normal * THICKNESS;
                (0..7)
                    .map(|i| {
                        let (s, c) = (i as f32 * TAU / 7.).sin_cos();
                        at + (lay.across * c + row.normal * s) * 0.00047
                    })
                    .collect()
            })
            .collect();
        seam.loft(&seam_spine, false, Inside::Axis);
        stitching(lay, side, seam);
    }
}

fn stitching(lay: &Lay, side: f32, seam: &mut MeshBuilder) {
    let w = lay.across * HALF * side;
    let count = (lay.run / 0.004).round() as u32;
    let thread = |i: f32, across: f32| {
        let row = lay.span(i / count as f32, 1.);
        row.p + w * across + row.normal * 0.00145
    };
    for i in 1..count.saturating_sub(1) {
        let a = i as f32;
        seam.tube(
            thread(a, 0.827),
            thread(a + 0.62, 0.827),
            0.00044,
            0.00044,
            6,
        );
    }
    for j in 0..12 {
        let along = |x: f32| {
            let t = x / 12.;
            thread(3. + t * (count as f32 - 6.), 0.76 - 1.52 * t)
        };
        seam.tube(along(j as f32), along(j as f32 + 0.62), 0.00044, 0.00044, 6);
    }
}
