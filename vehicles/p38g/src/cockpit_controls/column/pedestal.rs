//! Formed column, rounded cross-arm and fabric gaiter, in the same
//! pitching assembly. The lower collar and the arm end follow the line
//! between the two visible seams in Z-4972. The back is inferred.

use super::{column_top, pivot};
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
