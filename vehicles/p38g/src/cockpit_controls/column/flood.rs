//! The port end projects below the rounded casing in Z-4972.
//! The H/J manual, section I, fluorescent instrument lights, locates
//! the lighting unit on the forward side of the column. Application
//! to this G, the hidden end and the aperture are inferred.

use glam::Vec3;

use super::{MeshBuilder, hub};

const HALF: f32 = 0.0505;
const R: f32 = 0.0232;

fn centre() -> Vec3 {
    hub() + Vec3::new(-0.056, 0.137, -0.061)
}

fn axis() -> Vec3 {
    Vec3::new(1., 0., -0.207).normalize()
}

fn normal() -> Vec3 {
    Vec3::new(0.207, 1., 1.).normalize()
}

pub(super) fn lens() -> Vec3 {
    centre() + normal() * R
}

pub(super) fn build(metal: &mut MeshBuilder, body: &mut MeshBuilder) {
    let p = centre();
    let u = axis();
    let v = normal();
    let side = u.cross(v);
    metal.revolve(
        p,
        u,
        &[
            [-HALF + 0.009, R - 0.003],
            [-HALF + 0.012, R],
            [-0.031, R],
            [-0.030, R - 0.0011],
            [0.034, R - 0.0011],
            [0.035, R],
            [HALF - 0.003, R],
            [HALF, R - 0.002],
            [HALF, 0.],
        ],
        48,
    );
    body.casting(
        lens() - v * 0.001,
        u * 0.029,
        side * 0.009,
        v * 0.0014,
        0.004,
    );
    for k in -4..=4 {
        let at = p + u * (k as f32 * 0.005) + v * 0.0229;
        metal.tube(at - side * 0.009, at + side * 0.009, 0.0006, 0.0006, 8);
    }
    let socket = p - u * HALF;
    body.revolve(
        socket,
        u,
        &[
            [-0.018, 0.],
            [-0.018, 0.017],
            [-0.015, 0.021],
            [-0.012, 0.022],
            [0., 0.022],
            [0.001, R + 0.002],
            [0.008, R + 0.002],
            [0.009, R],
            [0.013, R],
            [0.014, R - 0.004],
        ],
        44,
    );
    metal.revolve(
        socket,
        u,
        &[
            [-0.020, 0.001],
            [-0.020, 0.009],
            [-0.019, 0.011],
            [-0.018, 0.011],
        ],
        32,
    );
    body.screw(socket - u * 0.020, -u, 0.004, 1.78);
    for i in 0..24 {
        let (a, b) = (i as f32 * std::f32::consts::TAU / 24.).sin_cos();
        let start = socket + (v * a + side * b) * 0.02195 - u * 0.011;
        body.tube(start, start + u * 0.009, 0.0008, 0.0008, 8);
    }
    for t in [0.014, 0.042] {
        let at = p + u * t;
        let attach = at + Vec3::new(0., -0.020, 0.042);
        metal.casting(
            at.lerp(attach, 0.5),
            u * 0.005,
            Vec3::Y * 0.019,
            (attach - at) * 0.5,
            0.004,
        );
        body.revolve(
            at,
            u,
            &[
                [-0.006, R - 0.003],
                [-0.005, R + 0.001],
                [0.005, R + 0.001],
                [0.006, R - 0.003],
            ],
            44,
        );
        metal.screw(at - Vec3::Y * (R + 0.0008), -Vec3::Y, 0.0027, 0.56);
    }
}
