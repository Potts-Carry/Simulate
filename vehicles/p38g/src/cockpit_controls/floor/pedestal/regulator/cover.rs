//! Pressed A-12 cover. Each of the eight teardrops has a narrow end
//! facing the hub and opens onto the corrugated diaphragm below.

use super::{
    CAP, GRIP_BLACK, MeshBuilder, P38MeshPrim, P38PartRole, X, Y, Z, fixed, mat, orientation, part,
};
use crate::mesh::plate::pierced_sheet;
use glam::{Quat, Vec2};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

const RADIUS: f32 = 0.0428;
const DEPTH: f32 = 0.0027;
const PITCH: f32 = 0.038;

fn radial(angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    Vec2::new(s, c)
}

fn ring(centre: Vec2, radius: f32, count: i32) -> Vec<Vec2> {
    (0..count)
        .map(|i| centre + radial(i as f32 * TAU / count as f32) * radius)
        .collect()
}

// The common tangents slope in towards the smaller semicircle. Retain
// the cylindrical ends so the surface under the rim catches light.
fn drop(angle: f32) -> Vec<Vec2> {
    let far = 0.0171;
    let near = 0.0075;
    let broad = 0.00397;
    let small = 0.00173;
    let edge = FRAC_PI_2 + f32::asin((broad - small) / (far - near));
    let arc = |r, w, start, end, n| {
        (0..=n).map(move |i| {
            let a = start + (end - start) * i as f32 / n as f32;
            radial(angle) * r + radial(angle + a) * w
        })
    };
    arc(far, broad, -edge, edge, 16)
        .chain(arc(near, small, edge, TAU - edge, 7))
        .collect()
}

fn face() -> P38MeshPrim {
    let outline = ring(Vec2::ZERO, RADIUS, 96);
    let boundary: Vec<_> = outline.into_iter().map(|v| v.to_array()).collect();
    let mut apertures = vec![ring(Vec2::ZERO, 0.00425, 36)];
    for i in 0..8 {
        let a = i as f32 * FRAC_PI_4;
        apertures.push(drop(a));
        apertures.push(ring(radial(a) * PITCH, 0.00108, 12));
    }
    let q = orientation();
    let mesh = pierced_sheet(&boundary, DEPTH / 2., apertures);
    fixed(
        "/P38g/CockpitInterior/Pedestal/oxygen_regulator/print",
        P38PartRole::DisplaySurface,
        mat([0.010, 0.009, 0.008], 0.18, 0.39),
        mesh.placed(
            CAP - q * Z * (DEPTH / 2.),
            q * Quat::from_rotation_x(-FRAC_PI_2),
        ),
    )
    .printed(CAP, q * X, q * Y, RADIUS)
}

fn diaphragm() -> P38MeshPrim {
    let mut press = MeshBuilder::new();
    press.revolve(
        CAP,
        orientation() * Z,
        &[
            [-0.0081, 0.],
            [-0.0081, 0.0226],
            [-0.0056, 0.0226],
            [-0.0050, 0.021],
            [-0.0051, 0.019],
            [-0.0061, 0.0174],
            [-0.0062, 0.016],
            [-0.0059, 0.015],
            [-0.0048, 0.0132],
            [-0.00465, 0.0125],
            [-0.0048, 0.0118],
            [-0.0058, 0.0106],
            [-0.0060, 0.0096],
            [-0.00575, 0.0085],
            [-0.0053, 0.0072],
            [-0.0052, 0.006],
            [-0.0052, 0.],
        ],
        64,
    );
    part("Diaphragm", mat([0.14, 0.127, 0.105], 0.58, 0.29), press)
}

fn lip(screws: &mut MeshBuilder) {
    screws.revolve(
        CAP,
        orientation() * Z,
        &[
            [-0.0038, 0.0412],
            [-0.0038, 0.0426],
            [-0.0035, 0.04305],
            [-0.003, 0.0432],
            [-0.0027, 0.04305],
            [-0.00256, 0.0427],
            [-0.00256, 0.0412],
            [-0.0038, 0.0412],
        ],
        80,
    );
}

pub(super) fn prims(screws: &mut MeshBuilder) -> Vec<P38MeshPrim> {
    let q = orientation();
    let n = q * Z;
    lip(screws);
    let mut seal = MeshBuilder::new();
    seal.revolve(
        CAP,
        n,
        &[
            [-0.0053, 0.],
            [-0.0053, 0.0048],
            [-0.0042, 0.0048],
            [-0.0036, 0.0042],
            [-0.0032, 0.003],
            [-0.0031, 0.],
        ],
        32,
    );
    let mut washers = MeshBuilder::new();
    for i in 0..8 {
        let angle = (i as f32 + 0.5) * FRAC_PI_4;
        let ray = q * radial(angle).extend(0.);
        let head = CAP + ray * 0.04053;
        washers.tube(head - n * 0.00014, head + n * 0.00016, 0.00218, 0.00213, 20);
        screws.screw(head + n * 0.00016, n, 0.00178, 1.9 + angle * 2.7);
    }
    let mut stops = MeshBuilder::new();
    for angle in [-111.5_f32, 4.] {
        let dot = CAP + q * radial(angle.to_radians()).extend(0.) * 0.0328;
        washers.tube(dot - n * 0.0003, dot + n * 0.00032, 0.00312, 0.003, 28);
        stops.tube(dot + n * 0.00028, dot + n * 0.00066, 0.00265, 0.00244, 24);
    }
    vec![
        face(),
        diaphragm(),
        part("OxygenSeal", mat([0.139, 0.024, 0.015], 0., 0.44), seal),
        part("OxygenDot", mat([0.86, 0.585, 0.143], 0.16, 0.35), stops),
        part("OxygenRings", GRIP_BLACK, washers),
    ]
}
