//! Starboard flap quadrant, shaded lamp and aileron trim. The cap
//! triangulates between Z-4972 and Z-4986. The brown scale, the offset at
//! the top of the lever and the curved gate follow the oblique view.
//! The detent spacing is an estimate. T.O. 01-75F-1 fig. 5 locates the
//! trim control inboard of the lever and the lamp behind it.

use super::{CADMIUM, ENAMEL_BLACK, GRIP_BLACK, KNOB_IVORY, WORN_STEEL, control, turn};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat};
use crate::stations::COCKPIT_GREEN;
use glam::Vec3;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const PIVOT: Vec3 = Vec3::new(0.388, 0.610, 0.159);
const CAP: Vec3 = Vec3::new(0.342, 0.561, 0.357);
const STEP: f32 = -0.174;
const TAB: Vec3 = Vec3::new(0.339, 0.656, 0.268);

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut prims = flap_lever();
    prims.extend(flank());
    prims.extend(trim());
    prims
}

fn flap_lever() -> Vec<P38MeshPrim> {
    let joint = [turn("flap_selector", PIVOT, X, STEP, 0.)];
    let mut arm = MeshBuilder::new();
    let mut knob = MeshBuilder::new();
    let mut wear = MeshBuilder::new();
    let reach = Vec3::new(0., CAP.y - PIVOT.y, CAP.z - PIVOT.z);
    let axis = reach.normalize();
    let edge = axis.cross(X);
    let elbow = PIVOT + axis * 0.146;
    let at = |inboard: f32, up: f32| elbow - X * inboard + axis * up;
    arm.casting(
        elbow.lerp(PIVOT, 0.50),
        axis * 0.073,
        edge * 0.008,
        X * 0.003,
        0.004,
    );
    let path = fair_curve(
        &[
            elbow - axis * 0.01,
            elbow,
            at(0.01, 0.020),
            at(0.036, 0.041),
            CAP,
        ],
        5,
    );
    arm.conduit(&path, 0.0053, 16);
    wear.tube(CAP - axis * 0.010 + X * 0.005, CAP, 0.0075, 0.009, 20);
    knob.ellipsoid(CAP, Vec3::splat(0.0162), 28, 16);
    let a = at(0.029, 0.036);
    let b = a - edge * 0.027;
    wear.casting(
        a.lerp(b, 0.5),
        edge * 0.015,
        axis * 0.0033,
        X * 0.007,
        0.003,
    );
    let trigger = fair_curve(
        &[
            b,
            b - axis * 0.003 + X * 0.012,
            elbow - edge * 0.022 + X * 0.003 + axis * 0.019,
            PIVOT + axis * 0.087 - edge * 0.023,
        ],
        4,
    );
    wear.conduit(&trigger, 0.0032, 12);
    wear.screw(a - X * 0.007, -X, 0.0028, 0.81);
    arm.tube(PIVOT - X * 0.009, PIVOT + X * 0.009, 0.017, 0.017, 24);
    let path = "/P38g/CockpitInterior/FlapLever";
    vec![
        control(path, ENAMEL_BLACK, arm, &joint),
        control(&format!("{path}/Knob"), GRIP_BLACK, knob, &joint),
        control(&format!("{path}/Wear"), WORN_STEEL, wear, &joint),
    ]
}

fn flank() -> Vec<P38MeshPrim> {
    let mut body = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    let mut dark = MeshBuilder::new();
    let mut cable = MeshBuilder::new();
    let c = Vec3::new(0.401, 0.584, 0.145);
    // Two cheeks support the arc with a through slot for the blade.
    for (x, dx) in [(0.369, 0.008), (0.419, 0.021)] {
        body.casting(Vec3::new(x, c.y, c.z), Y * 0.081, Z * 0.073, X * dx, 0.011);
    }
    body.casting(c - Z * 0.058, Y * 0.079, X * 0.039, Z * 0.012, 0.006);
    body.casting(c - X * 0.041, Y * 0.081, Z * 0.073, X * 0.003, 0.009);
    for dy in [-0.070, 0.070] {
        for dz in [-0.062, 0.062] {
            metal.screw(c + Vec3::new(-0.044, dy, dz), -X, 0.0034, dy * 35. + dz);
        }
    }
    gate(&mut metal, &mut dark);
    lamp(&mut dark, &mut metal);
    let line = fair_curve(
        &[
            Vec3::new(0.382, 0.517, 0.187),
            Vec3::new(0.410, 0.494, 0.257),
            Vec3::new(0.414, 0.546, 0.285),
            Vec3::new(0.415, 0.670, 0.302),
            Vec3::new(0.389, 0.744, 0.311),
            Vec3::new(0.343, 0.744, 0.337),
        ],
        6,
    );
    cable.conduit(&line, 0.0036, 12);
    [
        ("FlapGate", COCKPIT_GREEN, body),
        ("FlapGate/Detents", CADMIUM, metal),
        ("FlapGate/Channel", GRIP_BLACK, dark),
        ("FlapGate/Sheath", mat([0.43, 0.40, 0.32], 0., 0.60), cable),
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

fn gate(metal: &mut MeshBuilder, black: &mut MeshBuilder) {
    let dir = |t: f32| Vec3::new(0., t.sin(), t.cos());
    for s in [-1., 1.] {
        let rings = (0..=32)
            .map(|k| {
                let n = dir(k as f32 * 0.034 - 0.530);
                let a = PIVOT + X * (s * 0.008);
                let b = a + X * (s * 0.009);
                vec![a + n * 0.061, a + n * 0.088, b + n * 0.088, b + n * 0.061]
            })
            .collect::<Vec<_>>();
        metal.loft(&rings, true, Inside::Axis);
        let bead: Vec<_> = (0..=32)
            .map(|k| PIVOT + X * s * 0.016 + dir(k as f32 * 0.034 - 0.530) * 0.088)
            .collect();
        black.conduit(&bead, 0.0015, 8);
    }
    for i in -1..=3 {
        let n = dir(-0.237 - STEP * (i as f32 + 0.50));
        let c = PIVOT + X * 0.010 + n * 0.089;
        metal.casting(c, X * 0.006, n * 0.002, X.cross(n) * 0.0025, 0.0016);
    }
}

fn lamp(dark: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let face = Vec3::new(0.337, 0.531, 0.193);
    let axis = Vec3::new(-0.27, -0.35, 0.9).normalize();
    let base = face - axis * 0.092;
    metal.tube(base, base + X * 0.033, 0.008, 0.008, 14);
    dark.revolve(
        face,
        axis,
        &[
            [-0.099, 0.],
            [-0.099, 0.013],
            [-0.092, 0.021],
            [-0.050, 0.023],
            [-0.012, 0.026],
            [-0.008, 0.030],
            [-0.001, 0.030],
            [0., 0.024],
            [-0.009, 0.023],
            [-0.009, 0.],
        ],
        38,
    );
    metal.revolve(
        face,
        axis,
        &[
            [-0.004, 0.029],
            [-0.004, 0.031],
            [0., 0.031],
            [0.001, 0.025],
            [0., 0.024],
            [-0.008, 0.022],
        ],
        38,
    );
}

fn trim() -> Vec<P38MeshPrim> {
    let mut plate = MeshBuilder::new();
    let mut scale = MeshBuilder::new();
    let mut knob = MeshBuilder::new();
    let mut hub = MeshBuilder::new();
    let n = Vec3::new(-0.967, -0.253, 0.).normalize();
    let u = Z.cross(n);
    let joint = [turn("trim_aileron", TAB, -n, 2.36, 0.)];
    plate.casting(TAB - n * 0.011, u * 0.058, Z * 0.055, n * 0.011, 0.028);
    plate.revolve(
        TAB,
        n,
        &[
            [0., 0.055],
            [0.010, 0.054],
            [0.012, 0.051],
            [0.012, 0.048],
            [0.006, 0.046],
            [0.006, 0.],
        ],
        54,
    );
    for i in -12..=12 {
        let (s, c) = (i as f32 * 0.125).sin_cos();
        let r = u * s + Z * c;
        let len = if i % 4 == 0 { 0.004 } else { 0.002 };
        let at = TAB + n * 0.0062 + r * (0.044 - len);
        scale.slab(at, r * len, n.cross(r) * 0.0007, n * 0.0003);
    }
    for sign in [-1., 1.] {
        plate.screw(TAB + u * sign * 0.051 + n * 0.012, n, 0.0037, sign);
    }
    let centre = TAB + n * 0.022;
    knob.tube(TAB + n * 0.007, centre, 0.020, 0.016, 28);
    knob.fluted(TAB + n * 0.012, n, 0.022, 0.014, 42);
    let d = (u - Z * 0.36).normalize();
    hub.casting(
        centre + n * 0.008,
        d * 0.038,
        n.cross(d) * 0.006,
        n * 0.006,
        0.005,
    );
    hub.screw(centre + n * 0.014, n, 0.005, 0.33);
    let path = "/P38g/CockpitInterior/AileronTab";
    vec![
        control(path, GRIP_BLACK, knob, &joint),
        control(&format!("{path}/Pointer"), WORN_STEEL, hub, &joint),
        fixed(
            &format!("{path}/Bezel"),
            P38PartRole::CabinInterior,
            ENAMEL_BLACK,
            plate,
        ),
        fixed(
            &format!("{path}/Scale"),
            P38PartRole::CabinInterior,
            KNOB_IVORY,
            scale,
        ),
    ]
}
