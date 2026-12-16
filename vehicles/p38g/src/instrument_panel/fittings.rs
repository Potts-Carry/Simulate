//! Board relief visible in Z-4986 and on the surviving 43-2285 panel.
//! Hardware depths are estimates. The moving indicators are inside the glass.

use glam::Vec3;

use super::{BEZEL_PROUD_M, Opening};
use crate::mesh::MeshBuilder;

pub(super) fn add_relief(metal: &mut MeshBuilder, black: &mut MeshBuilder, o: &Opening) {
    if o.slot == super::compass::SLOT {
        return;
    }
    mounting_screws(metal, black, o);
    let centre = o.at(BEZEL_PROUD_M);
    let lip = o.dial_radius() + 0.00163;
    metal.revolve(
        centre,
        Vec3::NEG_Y,
        &[
            [-0.00009, lip + 0.00047],
            [0.00014, lip + 0.00047],
            [0.0004, lip + 0.00023],
            [0.00049, lip],
            [0.00039, lip - 0.00023],
            [0.00009, lip - 0.00045],
            [-0.00024, lip - 0.00045],
            [-0.00009, lip + 0.00047],
        ],
        72,
    );
    if o.slot == "directional_gyro" {
        super::windows::heading_knob(black, metal, o);
    }
}

fn mounting_screws(metal: &mut MeshBuilder, black: &mut MeshBuilder, o: &Opening) {
    // The other diagonal is under the projecting compass bracket.
    if o.slot == "clock" {
        stud(
            metal,
            black,
            o.at(0.) + Vec3::new(0.0247, 0., -0.0247),
            0.00284,
        );
        return;
    }
    // The gyros have no visible four-hole pattern.
    let half_pitch = match o.slot.as_str() {
        "directional_gyro" | "gyro_horizon" => return,
        _ if o.case_diameter_m < 0.065 => 0.02348,
        _ => 0.0314325,
    };
    let face = o.at(0.);
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            if x < 0. && z < 0. && o.slot == "flight_altimeter" {
                continue;
            }
            let p = face + Vec3::new(x, 0., z) * half_pitch;
            stud(metal, black, p, 0.00275);
        }
    }
}

fn stud(metal: &mut MeshBuilder, black: &mut MeshBuilder, p: Vec3, r: f32) {
    let n = Vec3::NEG_Y;
    black.tube(p, p + n * 0.0004, r * 1.3, r * 1.14, 16);
    metal.screw(p + n * 0.0004, n, r, 41. * p.x - 88. * p.z);
}

pub(super) fn board_hardware(metal: &mut MeshBuilder, black: &mut MeshBuilder) {
    let at = |x, z| Vec3::new(x, -super::BOARD_HALF_M, z);
    for [x, z] in [
        [0.0113, -0.0071],
        [0.116, -0.0076],
        [0.020, 0.0249],
        [0.104, 0.0249],
        [0.020, 0.1097],
        [0.104, 0.1097],
        [0.0119, -0.1073],
        [0.1159, -0.1071],
        [-0.1754, 0.1366],
        [-0.164, 0.1364],
    ] {
        stud(metal, black, at(x, z), 0.0039);
    }
}

// Circumferential and axial counts are in whole diamonds. Radius
// and axial half-pitch are in millimetres.
pub(super) fn knurl(
    grip: &mut MeshBuilder,
    centre: Vec3,
    base: f32,
    half: f32,
    teeth: i32,
    rows: i32,
) {
    use std::f32::consts::TAU;
    const N: Vec3 = Vec3::NEG_Y;
    const MM: f32 = 0.001;
    let (nodes, last) = (2 * teeth, 2 * rows);
    let out = |i: i32| {
        let (s, c) = (TAU * i.rem_euclid(nodes) as f32 / nodes as f32).sin_cos();
        Vec3::X * c + Vec3::Z * s
    };
    let node = |i, j| {
        let crest = (i + j) % 2 == 0 && (1..last).contains(&j);
        let radius = if crest { base + half * 0.67 } else { base };
        centre + MM * (out(i) * radius + N * (half * j as f32))
    };
    // Making each facet planar keeps the two crossing rows legible at
    // grazing incidence. Half diamonds finish the edges of the grip.
    for i in 0..nodes {
        for j in 0..=last {
            if (i + j) % 2 != 0 {
                continue;
            }
            let (l, t, r) = (node(i - 1, j), node(i, j), node(i + 1, j));
            if j > 0 {
                let p = node(i, j - 1);
                grip.polygon(&[l, p, t], out(i));
                grip.polygon(&[t, p, r], out(i));
            }
            if j < last {
                let q = node(i, j + 1);
                grip.polygon(&[l, t, q], out(i));
                grip.polygon(&[t, r, q], out(i));
            }
        }
    }
    for (j, sign) in [(0, -1.), (last, 1.)] {
        let ring = (0..nodes).map(|i| node(i, j)).collect::<Vec<_>>();
        let cap = centre + N * (MM * (half * j as f32));
        grip.cast_face(&ring, cap, N * sign);
    }
}
