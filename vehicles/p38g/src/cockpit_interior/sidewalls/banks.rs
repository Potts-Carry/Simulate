//! The five push buttons, top selector and two rectangular inserts on the
//! SCR-522 box are visible in T.O. 01-75FB-1 fig. 8 and Z-4972. The right
//! wing view shows the order, spacing and height of the buttons from above.
//! The boxes share neither a face nor a switch shaft.

use super::{Liners, radio, wall};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat};
use glam::Vec3;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const LIGHTS: Vec3 = Vec3::new(0.317, 0.172, 0.226);
const PORT: Vec3 = Vec3::new(-0.319, 0.178, 0.209);
// Eleven letters of the surface-control lock are common to both
// negatives. The overhanging ends and the orientation of the stencil
// around the bar are estimates.
pub(crate) const STENCIL: Vec3 = Vec3::new(0.3891, 0.1315, 0.3225);
pub(crate) const BAR: Vec3 = Vec3::new(0.04984, 0.99673, -0.06369);
pub(crate) const LOCK_RADIUS: f32 = 0.0123;

pub(crate) fn crown() -> Vec3 {
    let v = Z - X * 0.15;
    (v - BAR * v.dot(BAR)).normalize()
}
pub(crate) const LIGHTS_LEGEND: Vec3 = Vec3::new(0.3164, 0.155, 0.275);
pub(crate) const PORT_LEGEND: Vec3 = Vec3::new(-0.3184, 0.157, 0.256);

pub(super) fn populate(p: &mut Liners) -> Vec<P38MeshPrim> {
    let mut radio = MeshBuilder::new();
    let mut keys = MeshBuilder::new();
    let mut ivory = MeshBuilder::new();
    let mut housings = MeshBuilder::new();
    radio::populate(p, &mut radio, &mut keys);
    lighting(p, &mut housings, &mut ivory);
    stowage(p);
    connections(p);
    [
        ("RadioRemote", mat([0.016, 0.016, 0.018], 0.12, 0.58), radio),
        ("RadioKeys", mat([0.19, 0.012, 0.021], 0.05, 0.255), keys),
        (
            "LightingButton",
            mat([0.395, 0.341, 0.25], 0.02, 0.27),
            ivory,
        ),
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
    p.fittings.fluted(base + n * 0.016, n, 0.015, 0.011, 35);
    p.metal.revolve(
        base,
        n,
        &[
            [0.025, 0.014],
            [0.027, 0.014],
            [0.029, 0.012],
            [0.029, 0.010],
            [0.030, 0.010],
            [0.032, 0.008],
            [0.032, 0.],
        ],
        36,
    );
    p.fittings
        .tube(base + n * 0.031, base + n * 0.033, 0.008, 0.007, 32);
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
        dimmer(p, face + Vec3::new(0., 0.021, 0.042), n);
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
    let cap = LIGHTS + Vec3::new(0.018, -0.012, 0.071);
    p.metal.tube(cap, cap + Z * 0.003, 0.009, 0.009, 18);
    ivory.revolve(
        cap,
        Z,
        &[[0.003, 0.007], [0.009, 0.007], [0.012, 0.006], [0.013, 0.]],
        20,
    );
    for i in 0..4 {
        let base = LIGHTS + Vec3::new(-0.001, -0.004, 0.012 - i as f32 * 0.020);
        p.metal.toggle(base, -X, -Z * 0.17, 1.06);
    }
}

fn stowage(p: &mut Liners) {
    let c = STENCIL - crown() * LOCK_RADIUS + BAR * 0.024;
    p.loom.revolve(
        c,
        BAR,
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
    p.metal
        .tube(c + BAR * 0.219, c + BAR * 0.244, 0.007, 0.007, 16);
    p.metal.screw(c + BAR * 0.244, BAR, 0.005, 0.4);
    for station in [-0.25, 0.199] {
        let a = c + BAR * station;
        let anchor = wall(1., a.y, a.z.min(0.30), 0.014);
        // Turn the bracket down at the sill instead of crossing the
        // slot travelled by the glazed sash.
        let length = 0.028;
        let elbow = a + X * length;
        p.skin.casting(
            (elbow + anchor) * 0.5,
            Y * 0.013,
            Y.cross(elbow - anchor).normalize_or(X) * 0.004,
            (elbow - anchor) * 0.5,
            0.003,
        );
        p.skin.casting(
            a + X * length * 0.5,
            Y * 0.013,
            Z * 0.011,
            X * length * 0.5,
            0.004,
        );
        p.metal.revolve(
            a,
            BAR,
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
