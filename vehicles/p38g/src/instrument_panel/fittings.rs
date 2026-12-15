//! Board relief visible in Z-4986 and on the surviving 43-2285 panel.
//! Hardware depths are estimates. The moving indicators are inside the glass.

use glam::Vec3;

use super::{BEZEL_PROUD_M, Opening, ring};
use crate::mesh::{Inside, MeshBuilder};

pub(super) fn add_relief(metal: &mut MeshBuilder, black: &mut MeshBuilder, o: &Opening) {
    mounting_screws(metal, black, o);
    let centre = o.at(BEZEL_PROUD_M);
    let lip = o.dial_radius() + 0.0016;
    // Thin burnished retaining edge over the inset lens.
    let rings = [
        ring(centre, lip + 0.0005),
        ring(centre - Vec3::Y * 0.00055, lip),
        ring(centre, lip - 0.00045),
    ];
    metal.loft_open(&rings, Inside::Point(o.at(-0.05)));
    match o.slot.as_str() {
        "directional_gyro" => gyro_flange(black, metal, o),
        "flight_altimeter" => knob(black, metal, o, -0.74, -0.74),
        "magnetic_compass" => knob(black, metal, o, 0., -1.22),
        "gyro_horizon" => knob(black, metal, o, 0., -1.04),
        "clock" => knob(black, metal, o, -0.77, -0.76),
        _ => {}
    }
}

fn knob(black: &mut MeshBuilder, metal: &mut MeshBuilder, o: &Opening, x: f32, z: f32) {
    let at = o.at(0.) + Vec3::new(x, 0., z) * o.hole_radius();
    let y = Vec3::NEG_Y;
    metal.tube(at, at + y * 0.010, 0.007, 0.004, 20);
    let top = at + y * 0.022;
    black.tube(at + y * 0.009, top, 0.007, 0.008, 24);
    black.tube(top, top + y * 0.001, 0.008, 0.006, 24);
    for k in 0..18 {
        let (s, c) = (std::f32::consts::TAU * k as f32 / 18.).sin_cos();
        let radial = Vec3::new(s, 0., c);
        black.tube(
            at + y * 0.010 + radial * 0.007,
            top + radial * 0.008,
            0.00043,
            0.00043,
            6,
        );
    }
}

// Form the plate around the aperture. A solid backing would cover the dial.
fn gyro_flange(black: &mut MeshBuilder, metal: &mut MeshBuilder, o: &Opening) {
    let r = o.hole_radius();
    let border = |depth| {
        ring(o.at(depth), 1.)
            .into_iter()
            .map(|v| {
                let d = v - o.at(depth);
                let t = 1. / (d.x.abs().powi(10) + d.z.abs().powi(10)).powf(0.1);
                o.at(depth) + d * (r + 0.005) * t
            })
            .collect()
    };
    black.loft_open(
        &[border(0.), border(0.003), ring(o.at(0.003), r + 0.002)],
        Inside::Point(o.at(-0.04)),
    );
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            let at = o.at(0.003) + Vec3::new(x, 0., z) * (r - 0.004);
            metal.screw(at, Vec3::NEG_Y, 0.003, x + z * 0.3);
        }
    }
}

fn mounting_screws(metal: &mut MeshBuilder, black: &mut MeshBuilder, o: &Opening) {
    // The compass has no visible four-hole pattern. The plate carrying
    // the directional gyro has its own mounting screws.
    let half_pitch = match o.slot.as_str() {
        "magnetic_compass" | "directional_gyro" | "gyro_horizon" | "clock" => return,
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
    // The two jewels sit in separate sockets on one narrow escutcheon.
    let n = Vec3::NEG_Y;
    for lamp in super::cases::WARNING_LAMPS {
        let [x, z] = lamp.centre;
        let p = at(x, z);
        black.revolve(
            p,
            n,
            &[[0., 0.015], [0.003, 0.014], [0.004, 0.011], [0.003, 0.009]],
            24,
        );
        metal.revolve(
            p,
            n,
            &[
                [0.003, 0.012],
                [0.0042, 0.0115],
                [0.0042, 0.010],
                [0.003, 0.0095],
            ],
            24,
        );
    }
    black.casting(
        at(-0.3468, -0.1005) + n * 0.0004,
        Vec3::X * 0.0165,
        Vec3::Z * 0.037,
        n * 0.00052,
        0.012,
    );
    for z in [-0.067, -0.134] {
        metal.screw(at(-0.3468, z) + n * 0.00092, n, 0.0024, z * 60.);
    }
}
