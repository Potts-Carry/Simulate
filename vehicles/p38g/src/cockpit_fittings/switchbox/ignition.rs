//! Early B-5. The Lockheed photographs show the two lines below BOTH,
//! a flat-ended master and the small retaining points on the dial.
//! Use the L/R face for the legends and a Square D specimen for the
//! taper of the cast handles. Their heights and throws are estimates.
//! <https://i.ebayimg.com/images/g/Z10AAOSwLlZn5hgk/s-l1200.jpg>
//! <https://www.ima-usa.com/products/original-u-s-wwii-lockheed-p-38-lightning-a-c-type-b-5-engine-ignition-switch-by-square-d-company>

use std::f32::consts::{FRAC_PI_6, TAU};

use super::{BoxParts, Face, MeshBuilder, P38MeshPrim, Vec3, X, mat, tray, upper};
use crate::cockpit_controls::{control, turn};
use crate::mesh::Inside;

const ALLOY: crate::mesh::P38Material = mat([0.61, 0.588, 0.562], 0.964, 0.212);

pub(super) fn build(p: &mut BoxParts) -> [P38MeshPrim; 4] {
    let plane = upper();
    let [x, h] = tray::IGNITION;
    let a = plane.at(x, h);
    bezel(p, a, &plane);
    retainers(p, a, &plane);
    let n = plane.normal;
    let mut sheet = MeshBuilder::new();
    const R: f32 = 0.03834;
    sheet.tube(a + n * 0.0012, a + n * 0.0016, R, R, 56);
    [
        super::printed("ignition_b5", a, R, sheet),
        master(p, a, &plane),
        selector(p, a, &plane, -1.),
        selector(p, a, &plane, 1.),
    ]
}

fn bezel(p: &mut BoxParts, a: Vec3, plane: &Face) {
    let n = plane.normal;
    p.rims.revolve(
        a,
        n,
        &[
            [0.00269, 0.03995],
            [0.00283, 0.04017],
            [0.00310, 0.04016],
            [0.00334, 0.03996],
            [0.00341, 0.03910],
            [0.00324, 0.03881],
            [0.00279, 0.03864],
            [0.00269, 0.03995],
        ],
        64,
    );
    p.black.revolve(
        a,
        n,
        &[
            [0., 0.041],
            [0.002, 0.041],
            [0.00268, 0.040],
            [0.00268, 0.0386],
            [0.0012, 0.0384],
            [0.0012, 0.0347],
            [-0.005, 0.0347],
            [-0.005, 0.03515],
            [0., 0.03515],
            [0., 0.041],
        ],
        56,
    );
}

fn retainers(p: &mut BoxParts, a: Vec3, plane: &Face) {
    let n = plane.normal;
    let v = plane.up;
    for x in [-1., 1.] {
        for h in [-1., 1.] {
            let c = a + (X * x + v * h) * 0.03175;
            p.tin.revolve(
                c,
                n,
                &[
                    [0., 0.0046],
                    [0.00068, 0.00452],
                    [0.001, 0.00415],
                    [0.001, 0.0034],
                    [0.00037, 0.0032],
                    [0., 0.0032],
                    [0., 0.0046],
                ],
                20,
            );
            p.black.screw(c + n * 0.00031, n, 0.00312, x + 0.54 * h);
        }
    }
    for k in -1..=1 {
        let (s, c) = (TAU * k as f32 / 3.).sin_cos();
        let at = a + (X * s - v * c) * 0.0358;
        p.black
            .tube(at + n * 0.00160, at + n * 0.00222, 0.00235, 0.00213, 16);
        p.tin.screw(at + n * 0.00221, n, 0.00166, s + 0.17);
    }
}

// Long axis, offset along the section normal, half-width and half-depth,
// in mm. A finger pad flares only in side elevation. A circular sweep
// would make the handles too broad when viewed from above.
fn blade(mesh: &mut MeshBuilder, base: Vec3, tangent: Vec3, depth: Vec3, shape: &[[f32; 4]]) {
    let rings = shape
        .iter()
        .map(|&[along, offset, x, z]| {
            (0..16)
                .map(|i| {
                    let (s, c) = (TAU * i as f32 / 16.).sin_cos();
                    let curve = |t: f32| t.signum() * t.abs().powf(0.72);
                    base + (tangent * along + depth * (offset + z * curve(s)) + X * (x * curve(c)))
                        * 0.001
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    mesh.loft(&rings, false, Inside::Axis);
    for (row, sign) in [(rings.first(), -1.), (rings.last(), 1.)] {
        if let Some(pts) = row {
            let mid = pts.iter().sum::<Vec3>() / pts.len() as f32;
            mesh.cast_face(pts, mid, tangent * sign);
        }
    }
}

fn selector(p: &mut BoxParts, a: Vec3, plane: &Face, side: f32) -> P38MeshPrim {
    let n = plane.normal;
    let v = plane.up;
    let c = a + X * (side * 0.02115) - v * 0.00825;
    p.black.revolve(
        c,
        n,
        &[
            [0.0016, 0.00924],
            [0.00188, 0.00924],
            [0.0023, 0.00884],
            [0.0023, 0.0076],
            [0.0016, 0.0076],
            [0.0016, 0.00924],
        ],
        32,
    );
    let mut mesh = MeshBuilder::new();
    mesh.revolve(
        c,
        n,
        &[
            [0.00177, 0.],
            [0.00177, 0.00709],
            [0.00265, 0.00709],
            [0.00265, 0.00834],
            [0.00336, 0.00867],
            [0.00574, 0.00868],
            [0.00795, 0.00803],
            [0.00972, 0.00668],
            [0.01148, 0.00435],
            [0.01222, 0.00252],
            [0.0127, 0.],
        ],
        36,
    );
    blade(
        &mut mesh,
        c,
        -v,
        n,
        &[
            [-9.63, 5.15, 0.55, 2.0],
            [-7.2, 7.35, 1.6, 3.8],
            [-3., 9.3, 2.12, 4.13],
            [1., 9.86, 2.26, 4.21],
            [6.7, 10.42, 2.38, 4.36],
            [11., 11.48, 2.34, 3.77],
            [16., 12.2, 2.22, 4.46],
            [25., 12.9, 2.17, 6.16],
            [29.7, 12.96, 2.18, 6.6],
            [32.1, 12.96, 1.91, 6.16],
            [33.24, 12.88, 1.45, 4.27],
            [33.66, 12.85, 0.67, 2.53],
        ],
    );
    let name = if side < 0. {
        "MagnetoLeft"
    } else {
        "MagnetoRight"
    };
    control(
        &format!("/P38g/CockpitInterior/SwitchBoxes/{name}"),
        ALLOY,
        mesh,
        &[turn("magnetos", c, n, FRAC_PI_6 * side, 0.)],
    )
}

fn master(p: &mut BoxParts, a: Vec3, plane: &Face) -> P38MeshPrim {
    let n = plane.normal;
    let v = plane.up;
    let pin = a + v * 0.0183 + n * 0.0063;
    p.rubber.casting(
        pin - n * 0.00436,
        X * 0.00878,
        v * 0.00934,
        n * 0.00031,
        0.00163,
    );
    for side in [-1., 1.] {
        let ear = pin + X * (0.00863 * side);
        p.black.casting(
            ear - n * 0.00123,
            v * 0.0048,
            n * 0.00297,
            X * 0.00073,
            0.00188,
        );
        p.tin
            .tube(ear - X * 0.00073, ear + X * 0.00073, 0.00307, 0.00307, 20);
        p.tin
            .screw(ear + X * (side * 0.00073), X * side, 0.00191, 0.24);
    }
    let mut mesh = MeshBuilder::new();
    mesh.revolve(
        pin,
        X,
        &[
            [-0.0078, 0.],
            [-0.0078, 0.00156],
            [-0.00749, 0.00156],
            [-0.00749, 0.00328],
            [-0.0071, 0.00372],
            [-0.0067, 0.00383],
            [0.0067, 0.00383],
            [0.0071, 0.00372],
            [0.00749, 0.00328],
            [0.00749, 0.00156],
            [0.0078, 0.00156],
            [0.0078, 0.],
        ],
        24,
    );
    // The same X hinge fits the long wing silhouette and the short
    // foreshortened rectangle in Z-4986 at opposite ends of its arc.
    let down = 64.5_f32.to_radians();
    let dir = n * down.cos() - v * down.sin();
    blade(
        &mut mesh,
        pin,
        dir,
        dir.cross(X),
        &[
            [0., 0., 6.43, 2.07],
            [4.5, 0., 6.17, 1.95],
            [11., 0., 5.95, 1.92],
            [17.5, 0., 6.44, 2.19],
            [22., 0., 6.62, 2.29],
            [23.7, 0., 6.32, 2.1],
            [24.8, 0., 5.81, 1.53],
            [25.2, 0., 5.44, 0.85],
        ],
    );
    control(
        "/P38g/CockpitInterior/SwitchBoxes/IgnitionMaster",
        ALLOY,
        mesh,
        &[turn("ignition_master", pin, -X, 92_f32.to_radians(), 0.)],
    )
}
