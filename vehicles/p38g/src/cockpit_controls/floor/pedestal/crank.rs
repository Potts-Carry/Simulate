//! The two wing views locate the crank boss independently of the
//! handgrip. The throw, shaft rake and hidden bearing are estimates.

use super::{
    GRIP_WORN, Inside, KNOB_IVORY, MeshBuilder, P38MeshPrim, Parts, Vec3, WORN_STEEL, X, Y, Z,
    control, turn,
};
use crate::cockpit_placards::P38Placard;

const AXLE: Vec3 = Vec3::new(-0.012, 0.418, -0.123);
const GRIP: Vec3 = Vec3::new(0.024, 0.358, -0.098);
// Project the crank axis onto the scale so the divisions stay
// concentric with the hub despite the rake of the spindle.
const SCALE_Z: f32 = -0.151;
const RAKE: Vec3 = Vec3::new(-0.211, -0.127, 1.);
const SCALE: Vec3 = Vec3::new(
    AXLE.x + (SCALE_Z - AXLE.z) * RAKE.x,
    AXLE.y + (SCALE_Z - AXLE.z) * RAKE.y,
    SCALE_Z,
);

fn shaft() -> Vec3 {
    RAKE.normalize()
}

pub(super) fn crank(p: &mut Parts) -> Vec<P38MeshPrim> {
    markings(p);
    let n = shaft();
    let joint = [turn("trim_rudder", AXLE, -n, 2.36, 0.)];
    let mut spindle = MeshBuilder::new();
    let mut arm = MeshBuilder::new();
    let mut hand = MeshBuilder::new();
    spindle.revolve(
        AXLE,
        n,
        &[
            [-0.023, 0.],
            [-0.023, 0.0072],
            [-0.019, 0.008],
            [-0.015, 0.0075],
            [-0.013, 0.0085],
            [-0.012, 0.0085],
            [-0.011, 0.0074],
            [-0.003, 0.0075],
            [0.001, 0.008],
            [0.001, 0.],
        ],
        32,
    );
    spindle.screw(AXLE + n * 0.0088, n, 0.0043, -0.51);
    let end = GRIP - n * 0.014;
    spindle.tube(end - n * 0.005, end + n * 0.010, 0.005, 0.005, 20);
    hand.revolve(
        GRIP,
        n,
        &[
            [-0.008, 0.0048],
            [-0.008, 0.010],
            [-0.007, 0.011],
            [-0.004, 0.0118],
            [0.002, 0.0118],
            [0.005, 0.0105],
            [0.006, 0.009],
            [0.006, 0.004],
            [0.006, 0.],
        ],
        36,
    );
    spindle.screw(GRIP + n * 0.006, n, 0.0034, 0.49);
    lever(&mut arm, n, end);
    let path = "/P38g/CockpitInterior/RudderTab";
    vec![
        control(path, WORN_STEEL, spindle, &joint),
        control(&format!("{path}/Pointer"), GRIP_WORN, arm, &joint),
        control(&format!("{path}/Handle"), KNOB_IVORY, hand, &joint),
    ]
}

fn lever(mesh: &mut MeshBuilder, n: Vec3, end: Vec3) {
    let axis = (end - AXLE).normalize();
    let side = n.cross(axis).normalize();
    // The handle is higher than the root and flares around the pin.
    let rows = [
        (-0.010, 0., 0.001, 0.001),
        (-0.008, 0., 0.0075, 0.006),
        (-0.002, 0., 0.011, 0.0088),
        (0.002, 0., 0.011, 0.0088),
        (0.010, 0.002, 0.010, 0.0075),
        (0.025, 0.005, 0.009, 0.0065),
        (0.051, 0.003, 0.0077, 0.0057),
        (0.064, 0.001, 0.0082, 0.0056),
        (0.073, 0., 0.008, 0.0056),
        (0.078, 0., 0.0062, 0.005),
        (0.081, 0., 0.002, 0.003),
    ]
    .map(|(d, z, w, h)| {
        let c = AXLE + axis * d + n * z;
        (0..20)
            .map(|k| {
                let (s, r) = (std::f32::consts::TAU * k as f32 / 20.).sin_cos();
                c + side * r * w + n * s * h
            })
            .collect()
    });
    mesh.loft(&rows, true, Inside::Axis);
}

fn markings(p: &mut Parts) {
    let n = shaft();
    p.metal.revolve(
        AXLE,
        n,
        &[
            [-0.034, 0.013],
            [-0.027, 0.013],
            [-0.025, 0.011],
            [-0.0225, 0.011],
            [-0.0225, 0.0078],
            [-0.031, 0.0078],
        ],
        36,
    );
    let arc = (0..=40)
        .map(|i| {
            let (s, c) = (-0.85 + i as f32 * 0.0425).sin_cos();
            let d = X * s + Y * c;
            vec![SCALE + d * 0.026, SCALE + d * 0.028]
        })
        .collect::<Vec<_>>();
    p.white.loft_open(&arc, Inside::Point(SCALE - Z * 0.1));
    for k in -4..=4 {
        let (s, c) = (k as f32 * 0.207).sin_cos();
        let d = X * s + Y * c;
        let h = match k {
            0 => 0.010,
            -2 | 2 => 0.008,
            _ => 0.005,
        };
        p.white.slab(
            SCALE + d * (0.027 + h),
            d * h,
            Z.cross(d) * 0.00096,
            Z * 0.00021,
        );
    }
    p.white
        .slab(SCALE + Y * 0.054, Y * 0.0035, X * 0.0014, Z * 0.00023);
}

pub(super) fn legends(plates: &mut Vec<P38Placard>) {
    for (name, text, dx, dy, width, h) in [
        // Centre the heading over the unequal widths of LEFT and RIGHT.
        ("RudderLabel", "RUDDER", 0.00175, 0.070, 0.0155, 0.0049),
        ("RudderLeft", "LEFT", -0.012, 0.058, 0.0085, 0.0032),
        ("RudderRight", "RIGHT", 0.014, 0.058, 0.010, 0.0032),
    ] {
        plates.push(P38Placard {
            name,
            text,
            centre_m: (SCALE + X * dx + Y * dy + Z * 0.0001).to_array(),
            right_m: (X * width).to_array(),
            up_m: (Y * h).to_array(),
        });
    }
}
