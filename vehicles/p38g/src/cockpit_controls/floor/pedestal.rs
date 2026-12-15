//! The regulator, hose, primer and trim crank share the narrow pedestal
//! in the two wing photographs. Their positions are independent of the
//! valve selector pair on the left wall. Hidden box depth is inferred.

use std::f32::consts::TAU;

use super::{
    CADMIUM, ENAMEL_BLACK, GRIP_WORN, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, WORN_STEEL, X,
    Y, Z, control, fixed,
};
use crate::cockpit_controls::{GRIP_BLACK, KNOB_IVORY, turn};
use crate::mesh::{Inside, fair_curve, mat};

const CRANK: Vec3 = Vec3::new(-0.005, 0.437, -0.162);
const FACE: Vec3 = Vec3::new(-0.059, 0.600, -0.056);
const PRIMER: Vec3 = Vec3::new(0.058, 0.519, -0.147);

struct Parts {
    case: MeshBuilder,
    metal: MeshBuilder,
    hose: MeshBuilder,
    white: MeshBuilder,
    black: MeshBuilder,
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut p = Parts {
        case: MeshBuilder::new(),
        metal: MeshBuilder::new(),
        hose: MeshBuilder::new(),
        white: MeshBuilder::new(),
        black: MeshBuilder::new(),
    };
    base(&mut p);
    relief(&mut p);
    regulator(&mut p);
    coupling(&mut p);
    primer(&mut p);
    let mut parts = crank();
    for (name, m, b) in [
        ("Pedestal", ENAMEL_BLACK, p.case),
        ("Pedestal/Hardware", CADMIUM, p.metal),
        (
            "Pedestal/RegulatorHose",
            mat([0.243, 0.208, 0.160], 0., 0.77),
            p.hose,
        ),
        ("Pedestal/Controls", GRIP_BLACK, p.black),
        ("Pedestal/Enamel", KNOB_IVORY, p.white),
    ] {
        parts.push(fixed(
            &format!("/P38g/CockpitInterior/{name}"),
            P38PartRole::CabinInterior,
            m,
            b,
        ));
    }
    parts
}

fn base(p: &mut Parts) {
    let c = Vec3::new(-0.005, 0.478, -0.234);
    p.case.casting(c, X * 0.044, Y * 0.174, Z * 0.071, 0.007);
    p.case
        .casting(c + Z * 0.071, X * 0.045, Y * 0.175, Z * 0.002, 0.007);
    for s in [-1., 1.] {
        let side = c + X * s * 0.042;
        let tray = side + X * s * 0.029 + Y * 0.046 - Z * 0.021;
        p.case.casting(tray, X * 0.032, Y * 0.113, Z * 0.043, 0.022);
        p.case
            .casting(tray + Z * 0.043, X * 0.033, Y * 0.115, Z * 0.002, 0.027);
        for y in [-0.154, -0.069, 0.041, 0.084, 0.156] {
            p.metal.screw(
                c + X * s * 0.035 + Y * y + Z * 0.073,
                Z,
                0.0033,
                12. * y + s,
            );
        }
        let rim = tray + s * X * 0.026;
        for y in [-0.083, 0.052] {
            p.metal
                .screw(rim + Z * 0.045 + y * Y, Z, 0.0033, 0.35 * s - y);
        }
    }
    let axle = Vec3::new(0., 0.635, -0.120);
    p.case.casting(axle, X * 0.082, Y * 0.049, Z * 0.048, 0.006);
    p.case.casting(
        axle + Vec3::new(0., 0.064, 0.042),
        X * 0.090,
        Z * 0.123,
        Y * 0.016,
        0.009,
    );
    for s in [-1., 1.] {
        for t in [-1., 1.] {
            p.metal.screw(
                axle + Vec3::new(s * 0.084, 0.048, 0.040 + t * 0.111),
                -Y,
                0.0028,
                t,
            );
        }
    }
}

fn relief(p: &mut Parts) {
    let up = Vec3::new(0., 0.365, 0.931).normalize();
    let n = X.cross(up);
    let frame = [
        (-0.076, 0.016),
        (-0.038, 0.033),
        (0.041, 0.033),
        (0.047, 0.028),
    ];
    let rings = frame.map(|(dz, w)| {
        let a = FACE + up * dz;
        vec![
            a - X * w,
            a + X * w,
            a + X * w - n * 0.002,
            a - X * w - n * 0.002,
        ]
    });
    p.metal.loft(&rings, true, Inside::Axis);
    let edge = FACE + up * 0.047;
    let top = Vec3::new(FACE.x, 0.695, edge.z);
    p.case.casting(
        top.lerp(edge, 0.5) - Z * 0.004,
        X * 0.033,
        Y * ((top.y - edge.y) * 0.5),
        Z * 0.004,
        0.002,
    );
    for s in [-1., 1.] {
        let cheek = frame.map(|(dz, w)| {
            let a = FACE + up * dz + X * w * s;
            let b = Vec3::new(a.x, 0.695, a.z);
            vec![a, b, b - X * 0.003 * s, a - X * 0.003 * s]
        });
        p.case.loft(&cheek, true, Inside::Axis);
        p.black
            .screw(FACE + up * 0.036 + X * s * 0.026, n, 0.0026, 0.71 * s);
        p.black
            .screw(FACE - up * 0.031 + X * s * 0.026, n, 0.0026, 1.42 * s);
        p.metal
            .screw(edge + Y * 0.034 + X * s * 0.021, Z, 0.0029, 1.14 * s);
    }
    p.black.revolve(
        FACE,
        n,
        &[
            [0., 0.0255],
            [0.003, 0.025],
            [0.004, 0.024],
            [0.004, 0.0215],
            [0.002, 0.021],
        ],
        44,
    );
    p.white.tube(FACE, FACE + n * 0.002, 0.022, 0.022, 40);
    for i in -11..=11 {
        let (s, c) = (i as f32 * 0.21).sin_cos();
        let axis = up * c + X * s;
        let at = FACE + n * 0.0021 + axis * 0.018;
        p.case.slab(
            at,
            n.cross(axis) * 0.00045,
            axis * if i % 3 == 0 { 0.0023 } else { 0.0013 },
            n * 0.0002,
        );
    }
    p.black
        .tube(FACE + n * 0.002, FACE + n * 0.004, 0.002, 0.002, 14);
    let port = FACE + X * 0.011 - up * 0.045;
    p.metal.tube(port, port + n * 0.013, 0.010, 0.012, 16);
    p.white
        .tube(port + n * 0.013, port + n * 0.015, 0.010, 0.009, 22);
    p.metal.screw(port + n * 0.015, n, 0.0044, 0.78);
}

fn regulator(p: &mut Parts) {
    let c = Vec3::new(0.022, 0.611, -0.067);
    p.metal.revolve(
        c,
        Z,
        &[
            [-0.051, 0.039],
            [-0.044, 0.044],
            [-0.033, 0.045],
            [-0.026, 0.044],
            [-0.024, 0.047],
            [-0.019, 0.047],
            [-0.018, 0.044],
        ],
        44,
    );
    p.black.revolve(
        c,
        Z,
        &[
            [-0.023, 0.045],
            [-0.019, 0.046],
            [-0.012, 0.046],
            [-0.011, 0.044],
            [-0.005, 0.043],
            [0., 0.040],
            [0., 0.],
        ],
        48,
    );
    let d = -Y;
    p.metal.revolve(
        c - Z * 0.029,
        d,
        &[
            [0.032, 0.016],
            [0.052, 0.017],
            [0.055, 0.020],
            [0.060, 0.020],
            [0.064, 0.017],
            [0.065, 0.013],
        ],
        28,
    );
    for i in 0..10 {
        let (s, r) = (i as f32 * TAU / 10.).sin_cos();
        let axis = X * s + Y * r;
        p.case.casting(
            c + axis * 0.022 + Z * 0.001,
            axis * 0.015,
            Z.cross(axis) * 0.002,
            Z * 0.002,
            0.001,
        );
        if i % 2 == 0 {
            p.metal
                .screw(c + axis * 0.040 - Z * 0.003, Z, 0.0034, s * 3.);
        }
    }
    p.black.fluted(c, Z, 0.010, 0.006, 18);
    p.metal.screw(c + Z * 0.006, Z, 0.0043, 0.);
    let stem = c + Vec3::new(0.019, 0.037, 0.);
    p.black
        .tube(stem - Z * 0.019, stem + Z * 0.016, 0.015, 0.015, 24);
    p.metal.revolve(
        stem,
        Z,
        &[
            [0.014, 0.013],
            [0.016, 0.015],
            [0.020, 0.015],
            [0.026, 0.003],
            [0.026, 0.],
        ],
        32,
    );
    let elbow = c + Vec3::new(0.032, -0.015, -0.022);
    p.metal.tube(elbow, elbow + X * 0.022, 0.009, 0.009, 6);
    p.metal.tube(
        elbow + X * 0.016,
        elbow + X * 0.029 + Z * 0.024,
        0.003,
        0.003,
        10,
    );
    p.white.ellipsoid(
        elbow + X * 0.029 + Z * 0.024,
        Vec3::new(0.008, 0.004, 0.009),
        16,
        8,
    );
}

fn coupling(p: &mut Parts) {
    let tube = fair_curve(
        &[
            Vec3::new(0.022, 0.547, -0.096),
            Vec3::new(0.012, 0.522, -0.133),
            Vec3::new(0.026, 0.469, -0.150),
            Vec3::new(0.057, 0.412, -0.153),
            Vec3::new(0.061, 0.368, -0.165),
            Vec3::new(0.061, 0.344, -0.185),
        ],
        12,
    );
    p.hose.conduit(&tube, 0.0135, 20);
    for (i, pair) in tube.windows(2).enumerate() {
        let &[a, b] = pair else { continue };
        let n = (b - a).normalize();
        let mid = a.lerp(b, 0.5);
        let w = 0.50 * a.distance(b);
        if (5..54).contains(&i) {
            p.hose.revolve(
                mid,
                n,
                &[[-w, 0.0133], [-0.0006, 0.015], [0.0006, 0.015], [w, 0.0133]],
                20,
            );
        } else {
            p.black.tube(a, b, 0.0158, 0.0158, 20);
        }
    }
    for i in [4, 53] {
        if let (Some(a), Some(b)) = (tube.get(i), tube.get(i + 1)) {
            p.metal.tube(*a, *b, 0.0172, 0.0172, 26);
            p.metal
                .casting(*a + Z * 0.016, Y * 0.004, X * 0.007, Z * 0.002, 0.001);
            p.metal.screw(*a + Z * 0.018, Z, 0.003, 0.6);
        }
    }
    p.black.casting(
        Vec3::new(0.067, 0.358, -0.231),
        X * 0.024,
        Y * 0.031,
        Z * 0.048,
        0.010,
    );
}

fn primer(p: &mut Parts) {
    p.metal.revolve(
        PRIMER,
        Z,
        &[
            [-0.043, 0.031],
            [-0.039, 0.031],
            [-0.033, 0.028],
            [-0.033, 0.018],
            [-0.022, 0.018],
            [-0.019, 0.012],
            [0.021, 0.011],
            [0.027, 0.009],
        ],
        38,
    );
    p.black
        .tube(PRIMER - Z * 0.024, PRIMER - Z * 0.021, 0.019, 0.019, 28);
    let handle = PRIMER + Z * 0.030;
    p.black
        .ellipsoid(handle, Vec3::new(0.014, 0.029, 0.011), 24, 12);
    let arc: Vec<_> = (0..=40)
        .map(|i| {
            let (s, c) = (i as f32 * TAU / 40.).sin_cos();
            handle + Vec3::new(s * 0.010, c * 0.024, 0.005)
        })
        .collect();
    p.white.conduit(&arc, 0.0009, 8);
    for side in [-1., 1.] {
        p.white.slab(
            handle + Y * side * 0.010 + Z * 0.009,
            X * 0.009,
            Y * 0.001,
            Z * 0.0006,
        );
    }
    p.metal.screw(handle + Z * 0.011, Z, 0.0035, 0.6);
}

fn crank() -> Vec<P38MeshPrim> {
    let joint = [turn("trim_rudder", CRANK, -Z, 2.36, 0.)];
    let mut spindle = MeshBuilder::new();
    let mut paint = MeshBuilder::new();
    let mut hand = MeshBuilder::new();
    spindle.revolve(
        CRANK,
        Z,
        &[
            [0., 0.014],
            [0.005, 0.014],
            [0.009, 0.009],
            [0.034, 0.008],
            [0.036, 0.010],
            [0.044, 0.010],
            [0.045, 0.],
        ],
        24,
    );
    let start = CRANK + Z * 0.042;
    let end = Vec3::new(0.021, 0.373, -0.117);
    paint.tube(start, end, 0.01, 0.006, 20);
    paint.ellipsoid(start, Vec3::splat(0.010), 18, 10);
    spindle.tube(end, end + Z * 0.005, 0.006, 0.006, 18);
    hand.ellipsoid(end + Z * 0.010, Vec3::splat(0.008), 18, 10);
    spindle.screw(end + Z * 0.017, Z, 0.005, 0.38);
    let path = "/P38g/CockpitInterior/RudderTab";
    vec![
        control(path, WORN_STEEL, spindle, &joint),
        control(&format!("{path}/Pointer"), GRIP_WORN, paint, &joint),
        control(&format!("{path}/Handle"), CADMIUM, hand, &joint),
    ]
}
