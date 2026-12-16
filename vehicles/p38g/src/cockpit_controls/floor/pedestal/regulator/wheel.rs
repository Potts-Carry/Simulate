//! Dished cap with eight standing flutes. The pressed webs project
//! past the cone and pick up light even when viewed along its axis.

use super::{CAP, Inside, MeshBuilder, Vec3, X, Y, Z, orientation};
use std::f32::consts::FRAC_PI_4;

fn mast(body: &mut MeshBuilder, metal: &mut MeshBuilder, out: Vec3, n: Vec3, hub: Vec3) {
    let t = CAP + out * 0.0513;
    body.revolve(
        t,
        n,
        &[
            [-0.047, 0.],
            [-0.047, 0.0095],
            [-0.0455, 0.0115],
            [-0.015, 0.0115],
            [-0.013, 0.012],
            [-0.010, 0.012],
            [-0.009, 0.008],
            [0.0002, 0.008],
            [0.0005, 0.0075],
            [0.0005, 0.],
        ],
        36,
    );
    super::hose::inlet(body, metal, t - n * 0.041);
    let joint = CAP - n * 0.030;
    body.tube(joint + out * 0.035, joint + out * 0.054, 0.013, 0.012, 24);

    metal.revolve(
        hub,
        n,
        &[
            [0.0045, 0.],
            [0.0045, 0.0045],
            [0.0057, 0.0045],
            [0.0057, 0.0098],
            [0.006, 0.0104],
            [0.007, 0.0104],
            [0.0075, 0.0101],
            [0.0075, 0.],
        ],
        32,
    );
}

fn rib(mesh: &mut MeshBuilder, edges: &mut MeshBuilder, hub: Vec3, n: Vec3, run: Vec3) {
    let across = n.cross(run);
    let rows = [
        (0.002, 0.0146, 0.0176, 0.00069),
        (0.005, 0.0124, 0.0165, 0.0011),
        (0.0115, 0.0085, 0.0136, 0.00148),
        (0.014, 0.0085, 0.0120, 0.00154),
        (0.01545, 0.00835, 0.0107, 0.00136),
        (0.0159, 0.00875, 0.01025, 0.00104),
    ]
    .map(|(r, bottom, top, w)| {
        let base = hub + run * (r * 0.94);
        [
            (-1., bottom),
            (-0.91, top - 0.00065),
            (-0.52, top - 0.00010),
            (0., top),
            (0.52, top - 0.00010),
            (0.91, top - 0.00065),
            (1., bottom),
        ]
        .map(|(a, z)| base + across * (w * a) + n * z)
        .to_vec()
    });
    // Only the ridges catch finger wear. Keep the red paint down
    // in the valleys between spokes.
    let highlight = rows
        .iter()
        .filter_map(|rim| rim.get(3).copied())
        .collect::<Vec<_>>();
    edges.conduit(&highlight, 0.00038, 6);
    mesh.loft(&rows, false, Inside::Axis);
    for (row, sign) in [(rows.first(), -1.), (rows.last(), 1.)] {
        if let Some(rim) = row {
            let centre = rim.iter().copied().sum::<Vec3>() / rim.len() as f32;
            mesh.cast_face(rim, centre, run * sign);
        }
    }
}

pub(super) fn build(
    knob: &mut MeshBuilder,
    body: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    edges: &mut MeshBuilder,
) {
    let q = orientation();
    let n = q * Z;
    let radial = |angle: f32| q * (X * angle.sin() + Y * angle.cos());
    let out = radial(-133.6_f32.to_radians());
    let hub = CAP + out * 0.0461 - n * 0.00435;
    mast(body, metal, out, n, hub);
    knob.revolve(
        hub,
        n,
        &[
            [0.0069, 0.],
            [0.0069, 0.012],
            [0.0071, 0.0136],
            [0.0076, 0.0144],
            [0.0081, 0.01465],
            [0.0089, 0.0146],
            [0.0094, 0.0141],
            [0.011, 0.0105],
            [0.0149, 0.004],
            [0.0168, 0.0025],
            [0.0178, 0.0021],
            [0.0178, 0.],
        ]
        .map(|[z, r]| [z, r * 0.94]),
        56,
    );
    for i in 0..8 {
        rib(knob, edges, hub, n, radial(0.34 + i as f32 * FRAC_PI_4));
    }
    metal.screw(hub + n * 0.0178, n, 0.00185, 0.76);
}
