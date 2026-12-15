//! Board relief visible in Z-4986 and on the surviving 43-2285 panel.
//! Hardware depths are estimates. The moving indicators are inside the glass.

use glam::Vec3;

use super::{BEZEL_PROUD_M, Opening, ring};
use crate::mesh::{Inside, MeshBuilder};

pub(super) fn add_relief(metal: &mut MeshBuilder, black: &mut MeshBuilder, o: &Opening) {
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
            metal.tube(at, at - Vec3::Y * 0.002, 0.003, 0.0025, 12);
        }
    }
}
