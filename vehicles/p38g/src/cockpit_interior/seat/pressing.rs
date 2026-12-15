//! The high corners of the leading edge triangulate near Y 0.226,
//! Z 0.060 in the wing views. The straight crease meets the curved
//! return there. The back and the bed under the plate are inferred.

use super::{DEPTH, WIDTH};
use crate::mesh::{Inside, MeshBuilder, fair_curve};
use glam::Vec3;
use std::f32::consts::TAU;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

pub(super) fn pan(
    seat: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    edge: &mut MeshBuilder,
    base: Vec3,
    lean: f32,
) {
    let rows = bed(base, lean);
    seat.loft_open(&rows, Inside::Point(base - Y - Z));
    if let (Some(top), Some(front)) = (rows.first(), rows.last()) {
        edge.conduit(top, 0.0045, 12);
        edge.conduit(front, 0.0023, 10);
    }
    for side in [-1., 1.] {
        let mut profile = rows
            .iter()
            .filter_map(|row| if side < 0. { row.first() } else { row.last() })
            .copied();
        let mut aft = profile.by_ref().take(4).collect::<Vec<_>>();
        let Some(&start) = aft.last() else { return };
        let border = side_rim(start, base, side);
        aft.extend(border.iter().skip(1));
        edge.conduit(&aft, 0.0034, 12);
        let lower = std::iter::once(start).chain(profile).collect::<Vec<_>>();
        sidewall(seat, base, side, &lower, &border);
        fasteners(seat, metal, base, side);
    }
}

fn bed(base: Vec3, lean: f32) -> Vec<Vec<Vec3>> {
    let back = [
        (0.55, 0.181),
        (0.546, 0.199),
        (0.529, 0.215),
        (0.485, WIDTH),
        (0.29, WIDTH),
        (0.14, WIDTH),
        (0.065, WIDTH),
        (0.031, WIDTH),
        (0.014, WIDTH),
    ]
    .map(|(z, w)| (-lean * z + (0.048 - z).max(0.0_f32).powi(2) * 12., z, w, 0.));
    let base_rows = [
        (0.022, 0., 0.003),
        (0.034, -0.004, 0.006),
        (0.047, -0.005, 0.009),
        (0.065, 0.006, 0.012),
        (0.092, 0.027, 0.013),
        (0.125, 0.038, 0.010),
        (0.188, 0.048, 0.009),
        (0.264, 0.055, 0.007),
        (0.290, 0.058, 0.006),
        (0.304, 0.062, 0.004),
        (0.313, 0.068, 0.001),
        (0.316, 0.072, 0.001),
        (DEPTH, 0.073, 0.061),
    ]
    .map(|(y, z, h)| (y, z, WIDTH, h));
    back.into_iter()
        .chain(base_rows)
        .map(|(y, z, w, h)| {
            (0..=48)
                .map(|i| {
                    let u = i as f32 / 24. - 1.;
                    let rise = if y >= DEPTH {
                        u.abs().powf(2.1)
                    } else {
                        u.powi(8)
                    };
                    // Form a shallow well under the removable cover. Keep
                    // the rolled border of the pressing on the raised bed.
                    let inset = ((0.098 - (u * w).abs()) / 0.023).clamp(0., 1.)
                        * ((0.064 - (y - 0.121).abs()) / 0.025).clamp(0., 1.);
                    base + Vec3::new(u * w, y, z + h * rise - inset * 0.043)
                })
                .collect()
        })
        .collect()
}

fn side_rim(start: Vec3, base: Vec3, side: f32) -> Vec<Vec3> {
    let pt = |y, z| base + Vec3::new(side * WIDTH, y, z);
    fair_curve(
        &[
            start,
            pt(-0.077, 0.323),
            pt(-0.025, 0.248),
            pt(0.041, 0.210),
            pt(0.122, 0.188),
            pt(0.206, 0.166),
            pt(0.286, 0.146),
            pt(DEPTH, 0.134),
        ],
        8,
    )
}

fn sidewall(seat: &mut MeshBuilder, base: Vec3, side: f32, lower: &[Vec3], border: &[Vec3]) {
    // The two curved seams are not convex. Stitch by advancing the
    // nearest normalized sample, keeping the rolled boundary explicit.
    let mut i = 0usize;
    let mut j = 0usize;
    let normal = -side * X;
    while let (Some(&a), Some(&b)) = (lower.get(i), border.get(j)) {
        let lo = lower.get(i + 1);
        let hi = border.get(j + 1);
        let next = match (lo, hi) {
            (Some(&l), Some(_)) if (i + 1) * (border.len() - 1) < (j + 1) * (lower.len() - 1) => {
                i = i.wrapping_add(1);
                l
            }
            (_, Some(&u)) => {
                j = j.wrapping_add(1);
                u
            }
            (Some(&l), None) => {
                i = i.wrapping_add(1);
                l
            }
            (None, None) => break,
        };
        if (a - b).cross(next - b).length_squared() > 1e-15 {
            seat.polygon(&[a, b, next], normal);
        }
    }
    let fold = base + side * X * (WIDTH - 0.0012) + Z * 0.064;
    seat.casting(fold + Y * 0.206, Y * 0.090, Z * 0.007, X * 0.0014, 0.004);
}

fn fasteners(seat: &mut MeshBuilder, metal: &mut MeshBuilder, base: Vec3, side: f32) {
    let inward = -side * X;
    for (y, z) in [
        (0.305, 0.077),
        (0.246, 0.090),
        (0.178, 0.143),
        (0.13, 0.147),
        (0.087, 0.163),
        (0.07, 0.071),
    ] {
        let p = base + Vec3::new(side * WIDTH, y, z);
        seat.tube(p - inward * 0.0007, p + inward * 0.0013, 0.008, 0.006, 16);
        metal.screw(p + inward * 0.0013, inward, 0.0037, y * 36.);
    }
    let stop = base + Vec3::new(side * 0.195, 0.284, 0.063);
    seat.ellipsoid(stop, Vec3::new(0.018, 0.021, 0.005), 24, 12);
    metal.screw(stop + Z * 0.005, Z, 0.0038, side * 0.53);
}

pub(super) fn recess(base: Vec3, metal: &mut MeshBuilder) -> MeshBuilder {
    let p = base + Vec3::new(0., 0.121, 0.042);
    let mut plate = MeshBuilder::new();
    let up = Vec3::new(0., -0.17, 1.).normalize();
    let fore = up.cross(X);
    let rows = [
        (0., -0.031),
        (0., 0.001),
        (0.002, 0.003),
        (0.005, 0.003),
        (0.008, 0.),
    ]
    .map(|(d, z)| {
        (0..96)
            .map(|i| {
                let (s, c) = (TAU * i as f32 / 96.).sin_cos();
                let q = |a: f32| a.signum() * a.abs().powf(0.38);
                p + X * (0.110 - d) * q(c) + fore * (0.070 - d) * q(s) + up * z
            })
            .collect()
    });
    plate.loft(&rows, true, Inside::Axis);
    metal.revolve(
        p,
        up,
        &[[0., 0.030], [0.0008, 0.030], [0.0013, 0.028], [0.0013, 0.]],
        48,
    );
    for side in [-1., 1.] {
        for end in [-1., 1.] {
            let at = p + X * side * 0.082 + fore * end * 0.045;
            plate.tube(at, at + up * 0.0014, 0.011, 0.008, 16);
            metal.screw(at + up * 0.0013, up, 0.0045, side * end * 0.57);
        }
    }
    plate
}
