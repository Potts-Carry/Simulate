//! The regulator, hose, primer and trim crank share the narrow pedestal
//! in the two wing photographs. Their positions are independent of the
//! valve selector pair on the left wall. Hidden box depth is inferred.

mod crank;
mod flow;
mod primer;
mod regulator;

use super::{
    CADMIUM, ENAMEL_BLACK, GRIP_WORN, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, WORN_STEEL, X,
    Y, Z, control, fixed,
};
use crate::cockpit_controls::{GRIP_BLACK, KNOB_IVORY, turn};
use crate::mesh::{Inside, P38Material, mat};

const RAKE: f32 = 10.8_f32.to_radians();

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
    let pump = primer::build(&mut p);
    let mut parts = crank::crank(&mut p);
    parts.extend(indicator);
    parts.extend(pump);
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

// The well is arched. A flat box would reach into the wheel bay aft
// of the crank, where the raised cockpit floor forms the back wall.
fn base(p: &mut Parts) {
    let deck = -0.15135;
    let tunnel = [
        (0.383, -0.182, -0.050, 0.024),
        (0.395, -0.191, -0.057, 0.027),
        (0.426, -0.205, -0.058, 0.0295),
        (0.493, -0.268, -0.058, 0.0295),
        (0.517, -0.291, -0.052, 0.0295),
        (0.5274, -0.302, -0.048, 0.0295),
        (0.531, -0.302, -0.048, 0.0295),
        (0.648, -0.302, -0.048, 0.034),
    ]
    .map(|(y, bottom, left, right)| {
        let top = if y < 0.530 {
            primer::deck_height(y) - 0.0016
        } else {
            deck - 0.0025
        };
        vec![
            Vec3::new(left, y, top),
            Vec3::new(right, y, top),
            Vec3::new(right, y, bottom),
            Vec3::new(left, y, bottom),
        ]
    });
    p.case.loft(&tunnel, true, Inside::Axis);
    cover(p);
    p.black.casting(
        Vec3::new(-0.007, 0.589, deck - 0.0014),
        X * 0.0425,
        Y * 0.059,
        Z * 0.0014,
        0.003,
    );
    for x in [-0.043, 0.029] {
        p.metal
            .screw(Vec3::new(x, 0.551, deck), Z, 0.0033, 6.61 + x);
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

// Five fasteners in the wing pair give a 10.6 degree slope, close
// to the adjacent primer flange. The aft lip follows the crown over
// the stowed tyre. The thickness of the return is inferred.
fn cover(p: &mut Parts) {
    let surface = |y| primer::deck_height(y).max(crate::bays::nose_well_roof(0., y) + 0.0146);
    let edge = [
        (0.358, -0.054, 0.026),
        (0.3598, -0.0572, 0.0285),
        (0.3623, -0.0588, 0.02928),
        (0.366, -0.059, 0.02945),
        (0.369, -0.059, 0.02945),
        (0.372, -0.059, 0.02945),
        (0.382, -0.059, 0.02945),
        (0.424, -0.059, 0.02945),
        (0.505, -0.059, 0.02945),
        (0.525, -0.052, 0.02945),
        (0.529, -0.048, 0.029),
    ]
    .map(|(y, l, r)| {
        let z = surface(y);
        [
            (l + 0.00044, z),
            (r - 0.00044, z),
            (r, z - 0.00048),
            (r, z - 0.00168),
            (l, z - 0.00168),
            (l, z - 0.00048),
        ]
        .map(|(a, b)| Vec3::new(a, y, b))
        .to_vec()
    });
    p.black.loft(&edge, true, Inside::Axis);
    for (i, (x, y, r)) in [
        (-0.021, 0.3673, 0.0036),
        (-0.0384, 0.4001, 0.00245),
        (-0.0541, 0.4251, 0.0021),
        (-0.04945, 0.49386, 0.00205),
        (-0.0228, 0.5165, 0.00356),
    ]
    .into_iter()
    .enumerate()
    {
        let slope = (surface(y + 0.001) - surface(y - 0.001)) / 0.002;
        let n = (Z - Y * slope).normalize();
        p.metal
            .screw(Vec3::new(x, y, surface(y)), n, r, 0.48 + 0.51 * i as f32);
    }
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
