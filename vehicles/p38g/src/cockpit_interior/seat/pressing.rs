//! The high corners of the leading edge triangulate near Y 0.216,
//! Z 0.077 in the wing views. The straight crease meets the curved
//! return there. The back and the bed under the plate are inferred.

use super::{DEPTH, WIDTH};
use crate::mesh::{Inside, MeshBuilder, fair_curve};
use glam::Vec3;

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
    seat.loft_open(&rows, Inside::Winding);
    let outer = |rim: &[Vec3]| {
        rim.iter()
            .map(|&p| {
                let d = p - base;
                // Offset away from the occupant, retaining the shared seam
                // where the floor turns into the nearly vertical front lip.
                let fore =
                    ((d.y - 0.281) / 0.013).clamp(0., 1.) - ((0.052 - d.y) / 0.030).clamp(0., 1.);
                p + Vec3::new(d.x / WIDTH, fore, -1.) * 0.0015
            })
            .collect::<Vec<_>>()
    };
    let outside: Vec<_> = rows.iter().rev().map(|r| outer(r)).collect();
    seat.loft_open(&outside, Inside::Winding);
    if let (Some(top), Some(front)) = (rows.first(), rows.last()) {
        seat.loft_open(&[outer(top), top.clone()], Inside::Winding);
        seat.loft_open(&[front.clone(), outer(front)], Inside::Winding);
        edge.conduit(top, 0.0045, 12);
        edge.conduit(front, 0.0023, 10);
        if let Some(crease) = rows.iter().rev().nth(3) {
            edge.conduit(crease, 0.00145, 10);
        }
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
        let mut seam = [aft.clone(), outer(&aft)];
        if side > 0. {
            seam.reverse();
        }
        seat.loft_open(&seam, Inside::Winding);
        sidewall(seat, side, &lower, &border);
        sidewall(seat, -side, &outer(&lower), &outer(&border));
        let fold = base + side * X * (WIDTH - 0.0012) + Z * 0.064;
        seat.casting(fold + Y * 0.206, Y * 0.090, Z * 0.007, X * 0.0014, 0.004);

        fasteners(seat, metal, base, side);
    }
}

fn bed(base: Vec3, lean: f32) -> Vec<Vec<Vec3>> {
    let back = [
        (0.55, 0.151),
        (0.546, 0.168),
        (0.529, 0.184),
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
        (0.092, 0.030, 0.014),
        (0.125, 0.045, 0.012),
        (0.188, 0.062, 0.009),
        (0.252, 0.079, 0.008),
        (0.279, 0.083, 0.007),
        (0.297, 0.091, 0.004),
        (0.299, 0.091, 0.010),
        (0.304, 0.086, 0.036),
        (DEPTH, 0.081, 0.070),
    ]
    .map(|(y, z, h)| (y, z, WIDTH, h));
    back.into_iter()
        .chain(base_rows)
        .map(|(y, z, w, h)| {
            (0..=48)
                .map(|i| {
                    let u = i as f32 / 24. - 1.;
                    // The exposed line is almost straight between the
                    // two rolled ears. It runs obliquely across the pan.
                    let f = ((y - 0.19) / 0.107).clamp(0., 1.);
                    let skew = 0.0074 - 0.0044 * ((y - 0.299) / 0.012).clamp(0., 1.);
                    let rise = if y >= 0.304 {
                        let t = ((u.abs() - 0.24) / 0.71).clamp(0., 1.);
                        1.095 * t * t * (3. - 2. * t)
                            - 0.095 * ((u.abs() - 0.91) / 0.09).max(0.).powi(2)
                    } else if y >= 0.297 {
                        u.powi(16)
                    } else {
                        u.powi(8)
                    };
                    // Form a shallow well under the removable cover. Keep
                    // the rolled border of the pressing on the raised bed.
                    let inset = ((0.098 - (u * w).abs()) / 0.023).clamp(0., 1.)
                        * ((0.064 - (y - 0.121).abs()) / 0.025).clamp(0., 1.);
                    base + Vec3::new(u * w, y + u * f * skew, z + h * rise - inset * 0.053)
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
            pt(0.041, 0.231),
            pt(0.122, 0.211),
            pt(0.206, 0.184),
            pt(0.286, 0.159),
            pt(DEPTH + side * 0.003, 0.151),
        ],
        8,
    )
}

fn sidewall(seat: &mut MeshBuilder, side: f32, lower: &[Vec3], border: &[Vec3]) {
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
}

fn fasteners(seat: &mut MeshBuilder, metal: &mut MeshBuilder, base: Vec3, side: f32) {
    let inward = -side * X;
    for (y, z) in [
        (0.280, 0.113),
        (0.206, 0.137),
        (0.152, 0.187),
        (0.124, 0.185),
        (0.087, 0.163),
        (0.07, 0.071),
    ] {
        let p = base + Vec3::new(side * WIDTH, y, z);
        seat.tube(p - inward * 0.0018, p + inward * 0.0013, 0.006, 0.0048, 16);
        metal.screw(p + inward * 0.0013, inward, 0.0037, y * 36.);
    }
    let stop = base + Vec3::new(side * 0.204, 0.272 + side * 0.009, 0.090);
    let n = Vec3::new(-side * 0.21, -0.227, 1.).normalize();
    seat.revolve(
        stop,
        n,
        &[
            [-0.015, 0.],
            [-0.015, 0.017],
            [-0.002, 0.020],
            [0.001, 0.020],
            [0.0035, 0.016],
            [0.005, 0.006],
            [0.005, 0.],
        ],
        28,
    );
    metal.screw(stop + n * 0.005, n, 0.0038, side * 0.53);
}
