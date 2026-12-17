//! A plate over a geared dial is shown for the L-1 in AN 01-75FF-2
//! Fig. 76. Apply the architecture as a proxy. The G wing photos set
//! the relative positions of the screw, scale strokes and crank.
//! The pitch of the drive and the concealed end stops are inferred.

use super::{
    AXLE, Inside, KNOB_IVORY, MeshBuilder, P38MeshPrim, Parts, Vec3, X, control, shaft, turn,
};
use crate::mesh::fixed;
use crate::mesh::plate::{pierced_sheet, punched_plate};
use crate::mesh::{P38PartRole, mat};
use glam::{Mat3, Quat, Vec2};
use std::f32::consts::{PI, TAU};

const RADIUS: f32 = 0.0374;
const STEP: f32 = 0.18;
const DROP: f32 = 0.0395;

fn normal() -> Vec3 {
    Quat::from_rotation_x(super::super::RAKE) * Vec3::Z
}

fn polar(t: f32, r: f32) -> Vec2 {
    let (s, c) = t.sin_cos();
    Vec2::new(s, c) * r
}

fn mouth() -> Vec<Vec2> {
    let arc = |i| -0.909 + 1.818 * i as f32 / 22.;
    (0..=22)
        .map(|i| polar(arc(i), 0.0339))
        .chain((0..=22).rev().map(|i| polar(arc(i), 0.0178)))
        .collect()
}

fn perimeter() -> Vec<[f32; 2]> {
    let mut edge = vec![
        [-RADIUS, 0.0792],
        [-0.033, 0.0836],
        [0.023, 0.0836],
        [0.029, 0.0776],
        [RADIUS, 0.021],
    ];
    for i in 0..=36 {
        let t = PI * (0.5 + i as f32 / 36.);
        edge.push(polar(t, RADIUS).to_array());
    }
    edge
}

pub(super) fn plate(p: &mut Parts) -> [P38MeshPrim; 2] {
    let n = normal();
    let up = n.cross(X).normalize();
    let right = up.cross(n);
    let rotation = Quat::from_mat3(&Mat3::from_cols(right, -n, up));
    let c = AXLE - shaft() * DROP;
    let edge = perimeter();
    let hole = (0..48)
        .map(|i| polar(i as f32 * TAU / 48., 0.0108))
        .collect();
    let face = pierced_sheet(&edge, 0.00068, [hole, mouth()]).placed(c - n * 0.00068, rotation);
    let curb =
        punched_plate(&edge, 0.00162, &[([0., 0.], 0.03572)]).placed(c - n * 0.00298, rotation);
    // The stud is between the rim of the opening and the short
    // centre mark. Leave room beneath the plate for the rotating scale.
    for (i, [a, b]) in [[0., 0.03945], [-0.032, 0.071], [0.026, 0.064]]
        .into_iter()
        .enumerate()
    {
        p.metal.screw(
            c + right * a + up * b,
            n,
            if i == 0 { 0.00342 } else { 0.00245 },
            0.58 + i as f32,
        );
    }
    bearing(p, c, n);
    [
        fixed(
            "/P38g/CockpitInterior/Pedestal/TrimRim",
            P38PartRole::CabinInterior,
            mat([0.084, 0.077, 0.069], 0.58, 0.397),
            curb,
        ),
        fixed(
            "/P38g/CockpitInterior/Pedestal/rudder_trim/print",
            P38PartRole::DisplaySurface,
            mat([0.012, 0.011, 0.01], 0.11, 0.42),
            face,
        )
        .printed(c + up * 0.0231, right, up, 0.0605),
    ]
}

fn bearing(p: &mut Parts, c: Vec3, n: Vec3) {
    p.metal.revolve(
        c,
        n,
        &[
            [-0.0041, 0.00995],
            [-0.00023, 0.00995],
            [-0.00023, 0.01205],
            [0.00029, 0.01283],
            [0.00294, 0.01283],
            [0.00348, 0.01217],
            [0.00348, 0.00896],
            [-0.0041, 0.00896],
            [-0.0041, 0.00995],
        ],
        48,
    );
    // The bearing collar seats obliquely on the fixed flange.
    let n = shaft();
    p.metal.revolve(
        c,
        n,
        &[
            [0.0017, 0.00981],
            [0.00408, 0.01052],
            [0.00872, 0.01052],
            [0.00932, 0.0099],
            [0.00932, 0.00783],
            [0.0017, 0.00783],
            [0.0017, 0.00981],
        ],
        48,
    );
    p.black.revolve(
        c,
        n,
        &[
            [0.005, 0.01037],
            [0.005, 0.01096],
            [0.00642, 0.01096],
            [0.00642, 0.01037],
            [0.005, 0.01037],
        ],
        36,
    );
}

pub(super) fn scale() -> [P38MeshPrim; 2] {
    let n = normal();
    let c = AXLE - shaft() * DROP - n * 0.00237;
    let mut disc = MeshBuilder::new();
    disc.revolve(
        c,
        n,
        &[
            [-0.00155, 0.01078],
            [-0.00155, 0.0347],
            [-0.00121, 0.035],
            [-0.00031, 0.035],
            [0., 0.0347],
            [0., 0.01078],
            [-0.00155, 0.01078],
        ],
        72,
    );
    let mut strokes = MeshBuilder::new();
    graduations(&mut strokes, c, n);
    let joint = [turn("trim_rudder", c, n, 4. * STEP, 0.)];
    [
        control(
            "/P38g/CockpitInterior/RudderTab/Dial",
            mat([0.009, 0.008, 0.007], 0., 0.37),
            disc,
            &joint,
        ),
        control(
            "/P38g/CockpitInterior/RudderTab/Divisions",
            KNOB_IVORY,
            strokes,
            &joint,
        ),
    ]
}

fn graduations(mesh: &mut MeshBuilder, c: Vec3, n: Vec3) {
    let up = n.cross(X).normalize();
    let right = up.cross(n);
    let dir = |t: f32| up * t.cos() + right * t.sin();
    // The long strokes resolve roughly twenty degrees apart. A narrow
    // interval survives between each pair on the less obstructed side.
    let arc: Vec<Vec<Vec3>> = (0..=48)
        .map(|i| {
            let d = dir(-0.794 + i as f32 * 1.588 / 48.);
            [
                (0.02155, -0.00012),
                (0.02155, 0.00019),
                (0.02298, 0.00019),
                (0.02298, -0.00012),
            ]
            .map(|(r, h)| c + d * r + n * h)
            .to_vec()
        })
        .collect();
    mesh.loft(&arc, true, Inside::Axis);
    for k in -4..=4 {
        let d = dir(k as f32 * STEP);
        let (w, h) = if k == 0 {
            (0.00146, 0.00611)
        } else if k % 2 == 0 {
            (0.00093, 0.00553)
        } else {
            (0.00072, 0.00323)
        };
        mesh.slab(
            c + d * (0.02233 + h) + n * 0.000069,
            d * h,
            n.cross(d) * w,
            n * 0.00016,
        );
    }
}
