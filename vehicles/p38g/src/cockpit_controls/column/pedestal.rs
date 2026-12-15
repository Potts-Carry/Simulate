//! Formed column, rounded cross-arm and fabric gaiter, in the same
//! pitching assembly. The lower collar and the arm end follow the line
//! between the two visible seams in Z-4972. The back is inferred.

use super::{column_top, hub, pivot};
use crate::mesh::{Inside, MeshBuilder, fair_curve};
use glam::Vec3;
use std::f32::consts::TAU;

const COLLAR_RISE: f32 = 0.174;

fn at(dz: f32) -> Vec3 {
    let shaft = column_top() - pivot();
    pivot() + shaft * (dz / shaft.z)
}

// Smoothly change from a tube to a pressed rectangular head with
// longitudinal return lips. Each section gives half breadth and depth.
pub(super) fn upright(body: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let rings: Vec<_> = [
        (0.020, 0.023, 0.023, 1.),
        (0.181, 0.024, 0.026, 1.),
        (0.206, 0.027, 0.029, 1.),
        (0.222, 0.027, 0.029, 1.),
        (0.371, 0.027, 0.031, 0.94),
        (0.418, 0.027, 0.032, 0.86),
        (0.468, 0.028, 0.033, 0.75),
        (0.526, 0.029, 0.037, 0.56),
        (0.556, 0.030, 0.040, 0.44),
        (0.645, 0.031, 0.041, 0.43),
        (0.681, 0.032, 0.042, 0.43),
        (0.696, 0.029, 0.037, 0.56),
    ]
    .into_iter()
    .map(|(dz, w, d, n)| {
        (0..36)
            .map(|i| {
                let (s, c) = (TAU * i as f32 / 36.).sin_cos();
                at(dz)
                    + Vec3::new(
                        c.signum() * w * c.abs().powf(n),
                        s.signum() * d * s.abs().powf(n),
                        0.,
                    )
            })
            .collect()
    })
    .collect();
    body.loft(&rings, true, Inside::Axis);
    metal.revolve(
        at(COLLAR_RISE),
        Vec3::Z,
        &[
            [-0.006, 0.031],
            [-0.005, 0.033],
            [0.000, 0.033],
            [0.002, 0.031],
            [0.003, 0.024],
        ],
        36,
    );
    for sign in [-1., 1.] {
        for (i, z) in [
            0.438, 0.461, 0.483, 0.505, 0.527, 0.550, 0.580, 0.609, 0.638,
        ]
        .into_iter()
        .enumerate()
        {
            let p = at(z) + Vec3::X * sign * (0.014 + 0.004 * i as f32 / 8.);
            let a = p - Vec3::Y * (0.028 + (z - 0.438) * 0.068).min(0.041);
            metal.ellipsoid(a, Vec3::new(0.0031, 0.0023, 0.0031), 12, 6);
        }
        let path = [(0.199, 0.022), (0.404, 0.024), (0.51, 0.027), (0.64, 0.030)]
            .map(|(z, x)| at(z) + Vec3::new(sign * x, -0.014, 0.));
        body.conduit(&fair_curve(&path, 6), 0.0017, 10);
    }
    let axis = (column_top() - pivot()).normalize();
    for z in [0.217, 0.562] {
        let r = if z > 0.50 { 0.034 } else { 0.028 };
        body.revolve(
            at(z),
            axis,
            &[
                [-0.004, r],
                [-0.003, r + 0.0015],
                [0.003, r + 0.0015],
                [0.004, r],
            ],
            36,
        );
    }
}

pub(super) fn arm(body: &mut MeshBuilder, metal: &mut MeshBuilder, enamel: &mut MeshBuilder) {
    let root = hub() + Vec3::new(0., 0.084, -0.001);
    let head = column_top();
    let reach = (head - root) * 0.5;
    let w = reach.normalize();
    let depth = Vec3::Z.cross(w).normalize();
    let up = w.cross(depth);
    let centre = root + reach;
    body.casting(centre, reach * 1.08, up * 0.045, depth * 0.040, 0.029);
    body.casting(head, depth * 0.043, up * 0.044, w * 0.036, 0.026);
    let face = centre - depth * 0.040;
    let edge = face + up * 0.038;
    body.casting(edge, w * 0.135, up * 0.005, depth * 0.003, 0.003);
    arm_ends(body, metal, centre, w, depth, up);
    let lid = centre + w * 0.019 + up * 0.045;
    enamel.casting(lid, w * 0.057, depth * 0.028, up * 0.0015, 0.004);
    for side in [-1., 1.] {
        for end in [-1., 1.] {
            metal.screw(
                lid + side * w * 0.051 + end * depth * 0.022 + up * 0.0015,
                up,
                0.0023,
                side * 0.4,
            );
        }
    }
    body.casting(
        head + depth * 0.04 - up * 0.024,
        w * 0.023,
        up * 0.042,
        depth * 0.006,
        0.009,
    );
}

fn arm_ends(
    body: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    centre: Vec3,
    w: Vec3,
    depth: Vec3,
    up: Vec3,
) {
    // The lower gussets curve into the moulded cover at both ends.
    for side in [-1., 1.] {
        let base = centre + w * side * 0.121;
        let offset = |x, z| base - w * side * x + up * z;
        let rim = fair_curve(
            &[
                offset(0.061, -0.040),
                offset(0.026, -0.05),
                offset(0.008, -0.071),
                offset(0.002, -0.108),
            ],
            5,
        );
        let rings = rim
            .iter()
            .map(|&point| {
                let inboard = point + depth * 0.018;
                let outer = base + w * side * 0.014 + up * ((point - base).dot(up));
                vec![
                    inboard,
                    outer + depth * 0.017,
                    outer - depth * 0.027,
                    point - depth * 0.029,
                ]
            })
            .collect::<Vec<_>>();
        if side > 0. {
            body.loft(&rings, true, Inside::Axis);
        }
        let cover = base + w * side * 0.034;
        body.revolve(
            cover,
            w * side,
            &[[-0.009, 0.040], [0., 0.040], [0.003, 0.036], [0.003, 0.001]],
            32,
        );
        for i in 0..7 {
            let (s, c) = (TAU * i as f32 / 7.).sin_cos();
            metal.screw(
                cover + w * side * 0.003 + (depth * s + up * c) * 0.030,
                w * side,
                0.003,
                0.35 * i as f32,
            );
        }
        let strip = centre + w * side * 0.108;
        body.casting(
            strip + up * 0.045,
            w * 0.018,
            depth * 0.038,
            up * 0.002,
            0.007,
        );
        for x in [-0.009, 0.009] {
            for y in [-0.025, 0., 0.025] {
                metal.screw(
                    strip + up * 0.047 + w * x + depth * y,
                    up,
                    0.00245,
                    (x + y) * 179.,
                );
            }
        }
    }
}

// Rigid joints cannot stretch cloth. A fixed welt overlaps the lower
// lip of the pitching canvas so the hem stays on the floor at both stops.
pub(super) fn skirt() -> MeshBuilder {
    let mut welt = MeshBuilder::new();
    let base = pivot();
    welt.revolve(
        base,
        Vec3::Z,
        &[
            [0., 0.100],
            [0.003, 0.100],
            [0.005, 0.098],
            [0.005, 0.094],
            [0.023, 0.091],
            [0.043, 0.084],
            [0.060, 0.073],
            [0.072, 0.066],
            [0.079, 0.061],
            [0.079, 0.058],
            [0.071, 0.062],
            [0.048, 0.066],
            [0.014, 0.070],
            [0., 0.072],
        ],
        64,
    );
    welt
}

pub(super) fn gaiter() -> MeshBuilder {
    let mut canvas = MeshBuilder::new();
    let rings: Vec<_> = (0..=24)
        .map(|k| {
            let t = k as f32 / 24.;
            let z = 0.042 + t * (COLLAR_RISE - 0.042);
            let radius = 0.031 + 0.047 * (1. - t.powf(1.8));
            (0..72)
                .map(|i| {
                    let a = TAU * i as f32 / 72.;
                    let f = 0.32 * (5. * a - t).cos()
                        + 0.13 * (3. * a + 2. * t).sin()
                        + 0.55 * (8. * a + 2. * t).sin();
                    let fold = 0.010 * (1. - t) * (0.7 + 0.3 * (a + 11. * t).cos()) * f;
                    let d = radius + fold;
                    let hem = t * (1. - t) * (a * 3. + t * 7.).sin() * 0.007;
                    at(z) + Vec3::new(a.cos() * d * (0.81 + 0.19 * t), a.sin() * d, hem)
                })
                .collect()
        })
        .collect();
    for k in [0, 16, 34, 52] {
        let seam: Vec<_> = rings
            .iter()
            .take(24)
            .filter_map(|row: &Vec<Vec3>| row.get(k).copied())
            .collect();
        canvas.conduit(&seam, 0.0015, 7);
    }
    canvas.loft(&rings, true, Inside::Axis);
    canvas
}
