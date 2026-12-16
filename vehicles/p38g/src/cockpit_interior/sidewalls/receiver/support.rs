//! Bracket returns and cable route behind the plug are inferred.

use super::super::{radio, wall};
use super::{N, Receiver, U, V, Vec3, at, panel::PLUG};
use crate::mesh::fair_curve;

pub(super) fn build(r: &mut Receiver) {
    for sign in [-1., 1.] {
        saddle(r, sign * 32.);
    }
    let end = radio::drop_clip();
    let start = at(PLUG.x, PLUG.y, 34.);
    let cord = fair_curve(
        &[
            start,
            start + N * 0.012,
            Vec3::new(0.299, 0.212, 0.138),
            Vec3::new(0.302, 0.222, 0.149),
            Vec3::new(0.306, 0.235, 0.153),
            Vec3::new(0.312, 0.248, 0.154),
            Vec3::new(0.320, 0.256, 0.156),
            end - Vec3::Z * 0.018,
            end - Vec3::Z * 0.007,
        ],
        6,
    );
    r.lead.conduit(&cord, 0.0032, 16);
    r.trim.revolve(
        end,
        Vec3::NEG_Z,
        &[
            [0., 0.],
            [0., 0.0072],
            [0.002, 0.0072],
            [0.003, 0.006],
            [0.006, 0.006],
            [0.0067, 0.005],
            [0.012, 0.0043],
            [0.012, 0.],
        ],
        20,
    );
}

fn saddle(r: &mut Receiver, x: f32) {
    let start = at(x, 55.6, -109.);
    r.cradle
        .casting(start, U * 0.011, N * 0.032, V * 0.0015, 0.002);
    for d in [96., 121.] {
        let p = at(x, 57., -d);
        let q = wall(1., p.y, p.z, 0.002);
        let u = U * 0.009;
        let a = (q - p) * 0.5;
        r.cradle.slab(p + a, u, N * 0.0016, a);
        r.cradle
            .slab(p + a - u + U * 0.001 + N * 0.004, U * 0.001, N * 0.0045, a);
        r.cradle
            .casting(q, Vec3::Y * 0.012, Vec3::Z * 0.011, Vec3::X * 0.002, 0.003);
        for s in [-1., 1.] {
            r.trim.screw(
                q - Vec3::X * 0.002 + N * s * 0.006,
                -Vec3::X,
                0.003,
                x + d * s,
            );
        }
    }
}
