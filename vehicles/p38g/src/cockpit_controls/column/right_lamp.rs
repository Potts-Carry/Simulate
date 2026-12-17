//! The round, screened unit beside the flap lever in Z-4986,
//! also visible in T.O. 01-75F-1 fig. 5, item 31. The wing camera
//! looks into the space it would occupy if fixed. The H/J manual
//! places instrument lights on the front of the column. The inferred
//! mounting follows that arrangement. The louvres and back are estimates.

use glam::Vec3;
use std::f32::consts::TAU;

use super::{GRIP_BLACK, MeshBuilder, P38ControlJoint, P38MeshPrim, control};
use crate::mesh::mat;

// Centre of the rim at the wing-view pitch. In the front view this
// moves inboard of the quadrant to (293,390,332) mm in airframe axes.
const FACE: Vec3 = Vec3::new(293.4 / 1000., 667.2 / 1000., 318. / 1000.);

fn axis() -> Vec3 {
    Vec3::new(-0.059, 0.278, 0.959).normalize()
}

pub(super) fn prims(pitch: P38ControlJoint) -> Vec<P38MeshPrim> {
    let mut barrel = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    let mut bezel = MeshBuilder::new();
    let mut screen = MeshBuilder::new();
    let mut filter = MeshBuilder::new();
    housing(&mut barrel, &mut metal);
    support(&mut metal, &mut barrel);
    guard(&mut bezel, &mut screen, &mut filter);
    let alloy = mat([0.35, 0.34, 0.30], 0.81, 0.32);
    [
        ("Barrel", GRIP_BLACK, barrel),
        ("Hardware", alloy, metal),
        ("Rim", alloy, bezel),
        ("Screen", mat([0.062, 0.067, 0.066], 0.58, 0.34), screen),
        ("Filter", mat([0.013, 0.010, 0.021], 0.09, 0.13), filter),
    ]
    .into_iter()
    .map(|(label, finish, mesh)| {
        let path = format!("/P38g/CockpitInterior/ControlColumn/RightLamp/{label}");
        control(&path, finish, mesh, &[pitch])
    })
    .collect()
}

fn housing(barrel: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let n = axis();
    barrel.revolve(
        FACE,
        n,
        &[
            [-0.098, 0.],
            [-0.098, 0.012],
            [-0.095, 0.016],
            [-0.091, 0.018],
            [-0.056, 0.0198],
            [-0.014, 0.021],
            [-0.011, 0.023],
            [-0.009, 0.0261],
            [-0.007, 0.0266],
            [-0.0024, 0.0266],
            [-0.0004, 0.0255],
            [0., 0.0242],
            [-0.0014, 0.0175],
            [-0.0100, 0.0163],
            [-0.0100, 0.],
        ],
        48,
    );
    for z in [-0.077, -0.0745, -0.029] {
        let p = FACE + n * z;
        let radius = if z < -0.06 { 0.0195 } else { 0.021 };
        metal.tube(p, p + n * 0.0015, radius, radius, 32);
    }
}

fn support(metal: &mut MeshBuilder, barrel: &mut MeshBuilder) {
    let n = axis();
    let u = Vec3::X;
    let base = FACE - n * 0.085;
    let foot = Vec3::new(0.273, 0.556, base.z);
    let end = base - n.cross(u).normalize() * 0.017;
    let run = end - foot;
    let a = run.normalize();
    let b = a.cross(Vec3::Z).normalize();
    barrel.casting(foot, Vec3::Y * 0.008, u * 0.017, Vec3::Z * 0.019, 0.004);
    metal.casting(
        foot.lerp(end, 0.5),
        run * 0.52,
        b * 0.012,
        b.cross(a) * 0.0035,
        0.003,
    );
    for sign in [-1., 1.] {
        let at = foot + Vec3::Z * (0.013 * sign);
        metal.screw(at + Vec3::Y * 0.008, Vec3::Y, 0.0038, sign * 0.6);
        let p = base + u * (sign * 0.017);
        metal.tube(end, p, 0.003, 0.0035, 12);
        metal.screw(p + u * sign * 0.002, u * sign, 0.004, sign);
    }
}

fn guard(bezel: &mut MeshBuilder, screen: &mut MeshBuilder, filter: &mut MeshBuilder) {
    let n = axis();
    let u = Vec3::Y.cross(n).normalize();
    let v = n.cross(u);
    bezel.revolve(
        FACE,
        n,
        &[
            [-0.0017, 0.024],
            [-0.0004, 0.0248],
            [0.0005, 0.0238],
            [0.0006, 0.0182],
            [0., 0.0174],
            [-0.0017, 0.0174],
            [-0.0017, 0.024],
        ],
        64,
    );
    for i in 0..52 {
        let (s, c) = (TAU * i as f32 / 52.).sin_cos();
        let d = u * c + v * s;
        let p = FACE + n * 0.0006 + d * 0.0218;
        let r = if i % 4 == 0 { 0.00165 } else { 0.0009 };
        screen.slab(p, d * r, n.cross(d) * 0.00032, n * 0.00013);
    }
    filter.tube(FACE - n * 0.0104, FACE - n * 0.006, 0.0166, 0.0166, 40);
    for i in -8..=8 {
        let d = i as f32 * 0.002;
        let w = (0.0176_f32.powi(2) - d * d).sqrt();
        let p = FACE - n * 0.0028 + v * d;
        screen.slab(p, u * w, (v - n * 0.5) * 0.00029, (n + v * 0.5) * 0.00115);
    }
    for x in [-0.008, 0., 0.008] {
        let w = (0.0176_f32.powi(2) - x * x).sqrt();
        let p = FACE - n * 0.0041 + u * x;
        screen.tube(p - v * w, p + v * w, 0.00054, 0.00054, 8);
    }
}
