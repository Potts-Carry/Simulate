//! The regulator, hose, primer and trim crank share the narrow pedestal
//! in the two wing photographs. Their positions are independent of the
//! valve selector pair on the left wall. Hidden box depth is inferred.

mod crank;
mod flow;
mod regulator;
use std::f32::consts::TAU;

use super::{
    CADMIUM, ENAMEL_BLACK, GRIP_WORN, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, WORN_STEEL, X,
    Y, Z, control, fixed,
};
use crate::cockpit_controls::{GRIP_BLACK, KNOB_IVORY, turn};
use crate::mesh::{Inside, P38Material, fair_curve, mat};

struct Parts {
    jewel: MeshBuilder,
    case: MeshBuilder,
    metal: MeshBuilder,
    white: MeshBuilder,
    black: MeshBuilder,
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut p = Parts {
        jewel: MeshBuilder::new(),
        case: MeshBuilder::new(),
        metal: MeshBuilder::new(),
        white: MeshBuilder::new(),
        black: MeshBuilder::new(),
    };
    base(&mut p);
    let indicator = flow::build(&mut p);
    primer(&mut p);
    let mut parts = crank::crank(&mut p);
    parts.extend(indicator);
    parts.extend(regulator::prims());
    for (name, m, b) in [
        ("Pedestal", ENAMEL_BLACK, p.case),
        (
            "Pedestal/PressureLamp",
            mat([0.245, 0.024, 0.016], 0.11, 0.145),
            p.jewel,
        ),
        ("Pedestal/Hardware", CADMIUM, p.metal),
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

pub(crate) fn legends(plates: &mut Vec<crate::cockpit_placards::P38Placard>) {
    flow::legends(plates);
    crank::legends(plates);
}

// The well is arched. A flat box would reach into the wheel bay aft
// of the crank, where the raised cockpit floor forms the back wall.
fn base(p: &mut Parts) {
    let deck = -0.15135;
    let tunnel = [
        (0.372, -0.155),
        (0.393, -0.174),
        (0.426, -0.205),
        (0.493, -0.268),
        (0.5274, -0.302),
        (0.648, -0.302),
    ]
    .map(|(y, bottom)| {
        let left = -0.048;
        let right = 0.034;
        let upper = deck - 0.0025;
        vec![
            Vec3::new(left, y, upper),
            Vec3::new(right, y, upper),
            Vec3::new(right, y, bottom),
            Vec3::new(left, y, bottom),
        ]
    });
    p.case.loft(&tunnel, true, Inside::Axis);
    p.black.casting(
        Vec3::new(-0.007, 0.510, deck - 0.0014),
        X * 0.0425,
        Y * 0.138,
        Z * 0.0014,
        0.006,
    );
    for s in [-1., 1.] {
        for y in [0.381, 0.426, 0.491, 0.551] {
            let at = Vec3::new(-0.007 + s * 0.036, y, deck);
            p.metal.screw(at, Z, 0.0029, 12. * y + s);
        }
    }
    for at in [
        Vec3::new(-0.023, 0.518, deck),
        Vec3::new(-0.006, 0.465, deck),
    ] {
        p.metal.screw(at, Z, 0.0034, 0.83);
    }
    let tray = Vec3::new(0.058, 0.503, -0.17);
    p.case
        .casting(tray - Z * 0.0195, X * 0.045, Y * 0.067, Z * 0.0245, 0.033);
    p.metal
        .casting(tray + Z * 0.005, X * 0.046, Y * 0.068, Z * 0.001, 0.035);
    p.black
        .casting(tray + Z * 0.0065, X * 0.0455, Y * 0.0675, Z * 0.0006, 0.034);
    for a in [-0.026_f32, 0., 0.026] {
        let b = tray + X * 0.040 + Y * a + Z * 0.0071;
        p.metal.screw(b, Z, 0.0028, a * 75.);
    }
    let ear = Vec3::new(-0.073, 0.498, -0.198);
    p.case.casting(ear, X * 0.032, Y * 0.073, Z * 0.011, 0.012);
    p.black
        .casting(ear + Z * 0.011, X * 0.033, Y * 0.074, Z * 0.001, 0.013);
    for y in [0.442, 0.51, 0.554] {
        p.metal
            .screw(Vec3::new(-0.098, y, -0.186), Z, 0.003, 0.39 + y);
    }
    upright(p);
}

fn upright(p: &mut Parts) {
    let axle = Vec3::new(0., 0.634, -0.134);
    p.case.casting(axle, X * 0.080, Y * 0.050, Z * 0.019, 0.006);
    let frame = Vec3::new(0., 0.699, -0.115);
    p.case
        .casting(frame, X * 0.096, Z * 0.089, Y * 0.017, 0.006);
    for s in [-1., 1.] {
        p.case.casting(
            frame + X * s * 0.084 - Z * 0.052,
            X * 0.009,
            Y * 0.014,
            Z * 0.137,
            0.004,
        );
        for z in [-0.192, -0.040] {
            let at = Vec3::new(s * 0.090, 0.682, z);
            p.metal.screw(at, -Y, 0.003, s + z);
        }
    }
    for s in [-1., 1.] {
        let leg = Vec3::new(0.023 + 0.032 * s, 0.601, -0.135);
        p.metal.casting(leg, X * 0.011, Y * 0.040, Z * 0.020, 0.006);
        p.metal
            .screw(leg - Y * 0.027 + Z * 0.020, Z, 0.003, 0.5 * s);
    }
}

// T.O. 01-75F-1 Fig. 5 and both wing views show the tapered grip
// and the annular shoulder on the right-hand ledge.
fn primer(p: &mut Parts) {
    let face = Vec3::new(0.0575, 0.4882, -0.1042);
    p.metal.revolve(
        face,
        Z,
        &[
            [-0.059, 0.031],
            [-0.056, 0.0315],
            [-0.055, 0.030],
            [-0.055, 0.022],
            [-0.052, 0.020],
            [-0.045, 0.020],
            [-0.042, 0.018],
            [-0.041, 0.0125],
            [-0.036, 0.0125],
            [-0.034, 0.011],
            [-0.010, 0.0105],
            [-0.010, 0.],
        ],
        44,
    );
    p.black
        .tube(face - Z * 0.042, face - Z * 0.038, 0.0177, 0.0177, 24);
    for d in [-X, X, -Y, Y] {
        p.black
            .screw(face - Z * 0.055 + d * 0.026, Z, 0.0037, 1.78 + d.x);
    }
    let point = |a: f32, r: f32| {
        let (s, c) = a.sin_cos();
        face + Vec3::new(0.016 * s * (1. - 0.21 * c * c), 0.033 * c, 0.) * r
    };
    let rings = [
        (-0.019, 0.7),
        (-0.016, 0.91),
        (-0.012, 1.),
        (-0.006, 1.),
        (-0.003, 0.96),
        (-0.001, 0.90),
        (-0.00025, 0.84),
    ]
    .map(|(z, r)| {
        (0..48)
            .map(|i| point(TAU * i as f32 / 48., r) + Z * z)
            .collect()
    });
    p.black.loft(&rings, true, Inside::Axis);
    let rim = (0..=48)
        .map(|i| {
            let a = i as f32 * TAU / 48.;
            vec![point(a, 0.78), point(a, 0.875)]
        })
        .collect::<Vec<_>>();
    p.white.loft_open(&rim, Inside::Point(face - Z * 0.019));
    for s in [-1., 1.] {
        let y = Y * s;
        p.white
            .slab(face + y * 0.010, X * 0.010, y * 0.0012, Z * 0.00021);
        let tip = face + y * 0.023;
        for side in [-1., 1.] {
            p.white
                .tube(tip, tip - y * 0.007 + X * side * 0.004, 0.00085, 0.00085, 8);
        }
        p.white
            .slab(face + y * 0.018, X * 0.0009, y * 0.004, Z * 0.00019);
    }
    p.metal.screw(face, Z, 0.004, 0.65);
}
