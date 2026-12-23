//! Dual grooved aviation tyres (`28×7.7` nose, `40×14` mains) and sculpted gloss-white
//! wheel hubs with recessed rims, axle caps, and perimeter tie-bolt rings.

use std::f32::consts::TAU;

use glam::{DMat4, Vec3};

use crate::drawing::INCH_M;
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, circle_segments, part};
use crate::stations::{GEAR_STRUT_WHITE, TYRE_RUBBER};

pub(super) const NOSE_TYRE_RADIUS_M: f32 = 14.0 * INCH_M;
pub(super) const NOSE_TYRE_HALF_W_M: f32 = 0.5 * 7.7 * INCH_M;
pub(super) const NOSE_DUAL_HALF_SPACING_M: f32 = 0.5 * 13.5 * INCH_M;

pub(super) const MAIN_TYRE_RADIUS_M: f32 = 20.0 * INCH_M;
pub(super) const MAIN_TYRE_HALF_W_M: f32 = 0.5 * 14.0 * INCH_M;
pub(super) const MAIN_DUAL_HALF_SPACING_M: f32 = 0.5 * 26.0 * INCH_M;

#[allow(clippy::too_many_arguments)]
pub(super) fn build_dual_wheels(
    prims: &mut Vec<Wp3dMeshPrim>,
    path: &str,
    role: Wp3dPartRole,
    axle_center: Vec3,
    radius: f32,
    half_w: f32,
    dual_half_spacing: f32,
    bolts: u32,
) {
    let segs = circle_segments(radius).next_multiple_of(4);
    let mut tyres = MeshBuilder::new();
    let mut hubs = MeshBuilder::new();
    let mut profile: Vec<[f32; 2]> = TYRE_SECTION
        .iter()
        .map(|&[x, r]| [x * half_w, r * radius])
        .collect();
    add_circumferential_grooves(&mut profile, half_w, radius);

    for side in [-1.0_f32, 1.0] {
        let wheel_c = Vec3::X * (side * dual_half_spacing);
        tyres.revolve(wheel_c, Vec3::X, &profile, segs);
        add_wheel_hub(&mut hubs, wheel_c, radius, half_w, segs, side, bolts);
    }
    let rest = DMat4::from_translation(axle_center.as_dvec3());
    prims.push(part(path, role, TYRE_RUBBER, rest, tyres));
    prims.push(part(
        &format!("{path}Hub"),
        role,
        GEAR_STRUT_WHITE,
        rest,
        hubs,
    ));
}

fn add_wheel_hub(
    hub: &mut MeshBuilder,
    centre: Vec3,
    radius: f32,
    half_w: f32,
    segs: u32,
    outboard: f32,
    bolts: u32,
) {
    let rim: Vec<[f32; 2]> = HUB_SECTION
        .iter()
        .map(|&[x, r]| [x * half_w, r * radius])
        .collect();
    hub.revolve(centre, Vec3::X, &rim, segs);
    let axis = Vec3::X * outboard;
    // Sculpted gloss-white outboard hub cap & lug bolt ring (`ext_05`).
    let cap_base = centre + axis * (half_w * 0.72);
    hub.tube(
        cap_base,
        cap_base + axis * 0.022,
        radius * 0.145,
        radius * 0.118,
        20,
    );
    for i in 0..bolts {
        let a = TAU * i as f32 / bolts as f32;
        let bolt =
            centre + axis * (half_w * 0.68) + Vec3::new(0.0, a.sin(), a.cos()) * (radius * 0.285);
        hub.tube(bolt, bolt + axis * 0.014, 0.011, 0.010, 6);
    }
}

fn add_circumferential_grooves(section: &mut Vec<[f32; 2]>, half_w: f32, radius: f32) {
    for side in [-1.0_f32, 1.0] {
        for (x, r) in [
            (0.16_f32, 0.998_f32),
            (0.18, 0.997),
            (0.20, 0.978),
            (0.24, 0.978),
            (0.26, 0.996),
            (0.42, 0.990),
            (0.44, 0.988),
            (0.46, 0.970),
            (0.50, 0.970),
            (0.52, 0.986),
        ] {
            let at = side * x * half_w;
            let idx = section
                .iter()
                .position(|&[px, _]| px > at)
                .unwrap_or(section.len());
            section.insert(idx, [at, r * radius]);
        }
    }
}

const TYRE_SECTION: &[[f32; 2]] = &[
    [-0.82, 0.47],
    [-0.89, 0.51],
    [-0.95, 0.56],
    [-1.00, 0.68],
    [-0.98, 0.80],
    [-0.88, 0.89],
    [-0.72, 0.95],
    [-0.54, 0.985],
    [-0.28, 0.996],
    [0.0, 1.0],
    [0.28, 0.996],
    [0.54, 0.985],
    [0.72, 0.95],
    [0.88, 0.89],
    [0.98, 0.80],
    [1.00, 0.68],
    [0.95, 0.56],
    [0.89, 0.51],
    [0.82, 0.47],
];

const HUB_SECTION: &[[f32; 2]] = &[
    [-0.84, 0.0],
    [-0.84, 0.14],
    [-0.72, 0.18],
    [-0.68, 0.39],
    [-0.86, 0.43],
    [-0.88, 0.46],
    [-0.82, 0.475],
    [0.82, 0.475],
    [0.88, 0.46],
    [0.86, 0.43],
    [0.68, 0.39],
    [0.72, 0.18],
    [0.84, 0.14],
    [0.84, 0.0],
];
