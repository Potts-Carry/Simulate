//! The five push buttons, top selector and two rectangular inserts on the
//! SCR-522 box are visible in T.O. 01-75FB-1 fig. 8 and Z-4972. The right
//! wing view shows the order, spacing and height of the buttons from above.
//! The boxes share neither a face nor a switch shaft.

use super::{Liners, wall};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat};
use crate::stations::PANEL_BLACK;
use glam::Vec3;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const BOX: Vec3 = Vec3::new(0.325, 0.320, 0.181);
const LIGHTS: Vec3 = Vec3::new(0.332, 0.199, 0.175);
const PORT: Vec3 = Vec3::new(-0.329, 0.195, 0.157);
pub(crate) const LOCK: Vec3 = Vec3::new(0.378, 0.162, 0.308);
pub(crate) const LIGHTS_LEGEND: Vec3 = Vec3::new(0.3314, 0.180, 0.231);
pub(crate) const PORT_LEGEND: Vec3 = Vec3::new(-0.3284, 0.173, 0.204);

pub(super) fn populate(p: &mut Liners) -> Vec<P38MeshPrim> {
    let mut radio = MeshBuilder::new();
    let mut ivory = MeshBuilder::new();
    let mut housings = MeshBuilder::new();
    radio_case(p, &mut radio);
    buttons(p, &mut radio, &mut ivory);
    lighting(p, &mut housings, &mut ivory);
    stowage(p);
    connections(p);
    [
        ("RadioRemote", PANEL_BLACK, radio),
        ("IvoryKeys", mat([0.57, 0.505, 0.39], 0., 0.35), ivory),
        (
            "LightingCases",
            mat([0.236, 0.239, 0.181], 0.24, 0.41),
            housings,
        ),
    ]
    .into_iter()
    .map(|(name, m, b)| {
        fixed(
            &format!("/P38g/CockpitInterior/{name}"),
            P38PartRole::CabinInterior,
            m,
            b,
        )
    })
    .collect()
}

fn radio_case(p: &mut Liners, black: &mut MeshBuilder) {
    let c = BOX;
    black.casting(c + X * 0.029, Y * 0.071, Z * 0.045, X * 0.029, 0.0045);
    black.casting(c + X * 0.052, Y * 0.073, Z * 0.047, X * 0.0025, 0.003);
    for s in [-1., 1.] {
        let seam = c + Y * 0.070 * s;
        black.casting(seam + X * 0.022, Z * 0.045, X * 0.023, Y * 0.002, 0.003);
        let foot = c + Y * 0.053 * s;
        let end = wall(1., foot.y, foot.z, 0.005);
        p.skin.casting(
            end.lerp(foot + X * 0.054, 0.5),
            Y * 0.010,
            Z * 0.042,
            X * ((end.x - foot.x - 0.054) / 2.),
            0.004,
        );
        for t in [-1., 1.] {
            p.metal
                .screw(c + Y * 0.063 * s + Z * 0.037 * t, -X, 0.0029, t * 0.63 + s);
        }
    }
    for (dz, ht) in [(0.016, 0.0135), (-0.014, 0.012)] {
        let a = c + Z * dz;
        p.metal.casting(a, Y * 0.034, Z * ht, X * 0.0009, 0.0015);
        if dz < 0. {
            black.casting(
                a - X * 0.001,
                Y * 0.032,
                Z * (ht - 0.0015),
                X * 0.0004,
                0.001,
            );
        }
        for sign in [-1., 1.] {
            p.metal
                .screw(a - X * 0.0014 + Y * sign * 0.029, -X, 0.0016, sign * 1.19);
        }
    }
    let plug = c + Vec3::new(0.03, -0.022, -0.045);
    p.metal.tube(plug, plug - Z * 0.006, 0.021, 0.020, 8);
    p.metal.fluted(plug - Z * 0.006, -Z, 0.016, 0.013, 22);
    p.fittings
        .tube(plug - Z * 0.019, plug - Z * 0.028, 0.014, 0.007, 20);
    p.loom.conduit(
        &fair_curve(
            &[
                plug - Z * 0.024,
                plug - Z * 0.043,
                Vec3::new(0.377, 0.294, 0.063),
                Vec3::new(0.40, 0.221, 0.044),
                wall(1., 0.072, 0.058, 0.035),
            ],
            5,
        ),
        0.0053,
        12,
    );
}

fn buttons(p: &mut Liners, black: &mut MeshBuilder, ivory: &mut MeshBuilder) {
    let cover = BOX + Vec3::new(0.030, 0., 0.045);
    black.casting(cover, X * 0.031, Y * 0.074, Z * 0.0021, 0.003);
    for k in 0..5 {
        let a = Vec3::new(0.342, 0.376 - k as f32 * 0.0197, 0.228);
        p.metal.tube(a, a + Z * 0.0015, 0.0076, 0.0076, 24);
        black.tube(a + Z * 0.0015, a + Z * 0.003, 0.0068, 0.0065, 24);
        let length = if k == 0 { 0.009 } else { 0.0135 };
        ivory.revolve(
            a,
            Z,
            &[
                [0.002, 0.0056],
                [length - 0.0012, 0.0056],
                [length, 0.0050],
                [length + 0.0005, 0.0039],
                [length + 0.0005, 0.],
            ],
            22,
        );
        let socket = a + X * 0.022;
        p.metal.screw(socket, Z, 0.0023, k as f32 * 0.49);
        black.tube(
            socket + Y * 0.007,
            socket + Y * 0.007 + Z * 0.0013,
            0.0032,
            0.0032,
            14,
        );
    }
    for s in [-1., 1.] {
        let pin = cover + Vec3::new(0., s * 0.067, 0.002);
        p.metal.screw(pin, Z, 0.0032, 1.82 * s);
    }
    let base = Vec3::new(0.345, 0.261, 0.228);
    let dir = Vec3::new(0.32, -0.20, 0.926).normalize();
    p.metal.tube(base, base + Z * 0.004, 0.010, 0.010, 6);
    p.metal.revolve(
        base,
        dir,
        &[
            [0.002, 0.006],
            [0.007, 0.006],
            [0.010, 0.004],
            [0.031, 0.004],
        ],
        20,
    );
    p.fittings.revolve(
        base,
        dir,
        &[
            [0.009, 0.004],
            [0.011, 0.0052],
            [0.031, 0.0052],
            [0.034, 0.005],
            [0.035, 0.],
        ],
        24,
    );
}

fn dimmer(p: &mut Liners, base: Vec3, n: Vec3) {
    p.metal.tube(base, base + n * 0.003, 0.015, 0.015, 8);
    p.enamel.revolve(
        base,
        n,
        &[
            [0.003, 0.014],
            [0.007, 0.013],
            [0.008, 0.009],
            [0.014, 0.009],
            [0.016, 0.014],
            [0.020, 0.014],
        ],
        32,
    );
    p.fittings.fluted(base + n * 0.016, n, 0.015, 0.018, 35);
    p.metal.revolve(
        base,
        n,
        &[
            [0.031, 0.014],
            [0.034, 0.014],
            [0.036, 0.012],
            [0.036, 0.010],
            [0.037, 0.010],
            [0.039, 0.008],
            [0.039, 0.],
        ],
        36,
    );
    p.fittings
        .tube(base + n * 0.038, base + n * 0.040, 0.008, 0.007, 32);
}

fn lighting(p: &mut Liners, cases: &mut MeshBuilder, ivory: &mut MeshBuilder) {
    for (face, n) in [(PORT, X), (LIGHTS, -X)] {
        let body = face - n * 0.042;
        cases.casting(body, Y * 0.043, Z * 0.071, n * 0.042, 0.004);
        cases.casting(face - n * 0.004, Y * 0.044, Z * 0.072, n * 0.003, 0.003);
        let plate = face - Z * 0.018;
        p.enamel
            .casting(plate, Y * 0.039, Z * 0.044, n * 0.001, 0.003);
        for s in [-1., 1.] {
            for t in [-1., 1.] {
                p.metal.screw(
                    plate + n * 0.001 + Y * s * 0.034 + Z * t * 0.039,
                    n,
                    0.0027,
                    s * 0.72 + t,
                );
            }
            let top = body + Z * 0.071 + Y * s * 0.023;
            p.metal.screw(top, Z, 0.0028, 0.3 * s);
            let foot = wall(-n.x, body.y + s * 0.026, body.z, 0.008);
            let depth = (foot.x - body.x).abs() - 0.04;
            cases.casting(
                foot + n * depth * 0.5,
                Z * 0.056,
                Y * 0.012,
                n * depth * 0.5,
                0.004,
            );
        }
        dimmer(p, face + Vec3::new(0., 0.019, 0.039), n);
    }
    let port = PORT - X * 0.043 - Y * 0.043;
    p.enamel
        .casting(port, X * 0.037, Z * 0.065, Y * 0.001, 0.003);
    for s in [-1., 1.] {
        for t in [-1., 1.] {
            p.metal.screw(
                port + X * s * 0.032 + Z * t * 0.059 - Y * 0.001,
                -Y,
                0.0026,
                s + t * 0.6,
            );
        }
    }
    let cap = LIGHTS + Vec3::new(0.021, -0.019, 0.071);
    p.metal.tube(cap, cap + Z * 0.003, 0.009, 0.009, 18);
    ivory.revolve(
        cap,
        Z,
        &[[0.003, 0.007], [0.009, 0.007], [0.012, 0.006], [0.013, 0.]],
        20,
    );
    for i in 0..4 {
        let base = LIGHTS + Vec3::new(-0.001, 0., 0.012 - i as f32 * 0.020);
        p.metal.toggle(base, -X, -Z * 0.10, 0.91);
    }
}

fn stowage(p: &mut Liners) {
    let c = LOCK;
    p.loom.revolve(
        c,
        Y,
        &[
            [-0.312, 0.],
            [-0.312, 0.011],
            [-0.309, 0.012],
            [0.209, 0.012],
            [0.214, 0.011],
            [0.228, 0.011],
            [0.230, 0.],
        ],
        26,
    );
    p.metal.tube(c + Y * 0.219, c + Y * 0.244, 0.007, 0.007, 16);
    p.metal.screw(c + Y * 0.244, Y, 0.005, 0.4);
    for y in [-0.093, 0.34] {
        let anchor = wall(1., y, c.z, 0.014);
        let a = Vec3::new(c.x, y, c.z);
        let length = anchor.x - c.x;
        p.skin.casting(
            a + X * length * 0.5,
            Y * 0.013,
            Z * 0.011,
            X * length * 0.5,
            0.004,
        );
        p.metal.revolve(
            a,
            Y,
            &[
                [-0.009, 0.012],
                [-0.008, 0.014],
                [0.008, 0.014],
                [0.009, 0.012],
            ],
            24,
        );
        p.metal.screw(a - X * 0.014, -X, 0.004, 0.97);
    }
}

fn connections(p: &mut Liners) {
    for (side, face) in [(1., LIGHTS), (-1., PORT)] {
        let exit = face + Vec3::new(side * 0.032, -0.002, -0.071);
        p.metal.tube(exit, exit - Z * 0.013, 0.012, 0.010, 6);
        let points = fair_curve(
            &[
                exit,
                exit - Z * 0.026,
                wall(side, 0.179, 0.011, 0.037),
                wall(side, 0.152, -0.089, 0.032),
                wall(side, 0.203, -0.121, 0.030),
                wall(side, 0.375, -0.104, 0.029),
            ],
            6,
        );
        p.loom.conduit(&points, 0.008, 14);
        for i in [6, 12, 18, 24] {
            if let (Some(a), Some(b)) = (points.get(i - 1), points.get(i)) {
                p.metal.tube(*a, *b, 0.0095, 0.0095, 14);
            }
        }
    }
}
