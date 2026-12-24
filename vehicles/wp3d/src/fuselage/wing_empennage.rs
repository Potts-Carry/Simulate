//! Station-calibrated WP-3D main wing (`NACA 0014-1.10 -> 0012-1.10`) with true
//! trailing-edge cutouts for the 4-segment Fowler flaps and ailerons, plus thermal
//! anti-ice leading-edge bands, overwing walkways, fuel caps, drains, tie-downs, and wingtip lights.

use std::f32::consts::PI;

use glam::Vec3;

use crate::drawing::bl_to_x;
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, blend_joints, fixed, glowing};
use crate::stations::{
    ANTIGLARE_MATTE_BLACK, BARE_ALUMINUM, DEICE_BOOT_GREY, NOAA_GULL_GREY, wing_surface_point,
};

/// Chordwise cosine samples along the wing root fillets.
pub(crate) const WING_CHORD_STEPS: usize = 30;

const FLAP_INBD_BL: (f32, f32) = (68.0, 162.0);
const FLAP_INBD_STATIONS_BL: &[f32] = &[
    68.0, 78.0, 88.0, 91.0, 94.0, 97.0, 100.0, 103.0, 106.0, 109.0, 112.0, 115.0, 118.0, 121.0,
    124.0, 134.0, 148.0, 162.0,
];
const FLAP_OUTBD_BL: (f32, f32) = (212.0, 383.0);
const AILERON_BL: (f32, f32) = (383.0, 590.0);
const FLAP_HINGE_U: f32 = 0.78;
const AILERON_HINGE_U: f32 = 0.74;

/// Builds the main wing skin, trailing-edge coves, service hardware, and wingtip lights.
pub(crate) fn wing_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(10);
    build_main_wing(&mut prims);
    build_wing_service_hardware(&mut prims);
    build_wingtip_lights(&mut prims);
    prims
}

/// Cosine-spaced chordwise samples in `[0, 1]`.
pub(crate) fn cosine_us(steps: usize) -> Vec<f32> {
    (0..=steps)
        .map(|i| 0.5 * (1.0 - (PI * i as f32 / steps as f32).cos()))
        .collect()
}

/// Chord fractions common to all wing panels. One cut short for a flap or an aileron stops at
/// that hinge line, so neighbouring panels meet point to point and no light shows between them.
fn wing_chord_us() -> Vec<f32> {
    let mut us = vec![0.0];
    for (from, to, steps) in [
        (0.0, AILERON_HINGE_U, 26),
        (AILERON_HINGE_U, FLAP_HINGE_U, 2),
        (FLAP_HINGE_U, 1.0, 8),
    ] {
        us.extend(
            cosine_us(steps)
                .iter()
                .skip(1)
                .map(|t| from + (to - from) * t),
        );
    }
    us
}

fn build_main_wing(prims: &mut Vec<Wp3dMeshPrim>) {
    let us = wing_chord_us();
    let mut upper = MeshBuilder::new();
    let mut lower = MeshBuilder::new();
    let mut coves = MeshBuilder::new();

    let centre_xs = [bl_to_x(-65.0), 0.0, bl_to_x(65.0)];
    loft_wing_band(&mut upper, &centre_xs, &us, true);
    loft_wing_band(&mut lower, &centre_xs, &us, false);
    close_trailing_edge(&mut lower, &centre_xs, wing_surface_point);

    let bands: &[(&[f32], Option<f32>)] = &[
        (&[65.0, FLAP_INBD_BL.0], None),
        (FLAP_INBD_STATIONS_BL, Some(FLAP_HINGE_U)),
        (&[FLAP_INBD_BL.1, 187.0, FLAP_OUTBD_BL.0], None),
        (
            &[FLAP_OUTBD_BL.0, 254.3, 320.0, 357.2, FLAP_OUTBD_BL.1],
            Some(FLAP_HINGE_U),
        ),
        (
            &[AILERON_BL.0, 440.0, 500.0, 550.0, AILERON_BL.1],
            Some(AILERON_HINGE_U),
        ),
        (&[AILERON_BL.1, 594.0, 595.5, 596.8, 597.6, 598.0], None),
    ];

    for side in [-1.0_f32, 1.0] {
        for &(bls, cut_u) in bands {
            let xs: Vec<f32> = bls.iter().map(|&bl| side * bl_to_x(bl)).collect();
            let u_end = cut_u.unwrap_or(1.0);
            let fixed_us: Vec<f32> = us.iter().copied().filter(|&u| u < u_end + 1e-4).collect();
            loft_wing_band(&mut upper, &xs, &fixed_us, true);
            loft_wing_band(&mut lower, &xs, &fixed_us, false);
            if let Some(hinge_u) = cut_u {
                add_wing_cove(&mut coves, &xs, &us, hinge_u, side);
            } else {
                close_trailing_edge(&mut lower, &xs, wing_surface_point);
            }
        }
        cap_wing_tip(&mut upper, side * bl_to_x(598.0), &us, side);
    }
    blend_joints(&mut [&mut upper]);
    blend_joints(&mut [&mut lower]);

    prims.push(fixed(
        "/Wp3d/Wing/UpperSkin",
        Wp3dPartRole::WingStructure,
        NOAA_GULL_GREY,
        upper,
    ));
    prims.push(fixed(
        "/Wp3d/Wing/LowerSkin",
        Wp3dPartRole::WingStructure,
        NOAA_GULL_GREY,
        lower,
    ));
    prims.push(fixed(
        "/Wp3d/Wing/TrailingCovesHardware",
        Wp3dPartRole::CabinExterior,
        ANTIGLARE_MATTE_BLACK,
        coves,
    ));
}

/// Closes a flat section, given as pairs of points on its two sides, facing `outward`.
pub(super) fn close_rib(
    mesh: &mut MeshBuilder,
    pairs: impl Iterator<Item = [Vec3; 2]>,
    outward: Vec3,
) {
    let rows: Vec<Vec<Vec3>> = pairs.map(Vec::from).collect();
    if let Some(&point) = rows.first().and_then(|row| row.first()) {
        mesh.loft_open(&rows, Inside::Point(point - outward));
    }
}

/// Closes the blunt trailing edge between the upper and the lower skin along `xs`.
pub(super) fn close_trailing_edge(
    mesh: &mut MeshBuilder,
    xs: &[f32],
    surface: fn(f32, f32, bool) -> Vec3,
) {
    let rows: Vec<Vec<Vec3>> = xs
        .iter()
        .map(|&x| vec![surface(x, 1.0, true), surface(x, 1.0, false)])
        .collect();
    mesh.loft_open(&rows, Inside::Point(Vec3::new(0.0, 20.0, 0.0)));
}

fn loft_wing_band(mesh: &mut MeshBuilder, xs: &[f32], us: &[f32], upper: bool) {
    let rows: Vec<Vec<Vec3>> = xs
        .iter()
        .map(|&x| {
            us.iter()
                .map(|&u| wing_surface_point(x, u, upper))
                .collect()
        })
        .collect();
    let inside_z = if upper { -12.0 } else { 12.0 };
    mesh.loft_open(&rows, Inside::Point(Vec3::new(0.0, 0.0, inside_z)));
}

fn add_wing_cove(mesh: &mut MeshBuilder, xs: &[f32], us: &[f32], hinge_u: f32, side: f32) {
    let rear_spar: Vec<Vec<Vec3>> = xs
        .iter()
        .map(|&x| {
            vec![
                wing_surface_point(x, hinge_u, true),
                wing_surface_point(x, hinge_u, false),
            ]
        })
        .collect();
    mesh.loft_open(&rear_spar, Inside::Point(Vec3::new(0.0, 20.0, 0.0)));

    for (edge_x, out_sign) in [(xs.first(), side), (xs.last(), -side)] {
        if let Some(&x) = edge_x {
            let rib = us
                .iter()
                .filter(|&&u| u > hinge_u - 1e-4)
                .map(|&u| [true, false].map(|upper| wing_surface_point(x, u, upper)));
            close_rib(mesh, rib, Vec3::X * out_sign);
        }
    }
}

fn cap_wing_tip(upper: &mut MeshBuilder, tip_x: f32, us: &[f32], side: f32) {
    let ring: Vec<Vec3> = us
        .iter()
        .map(|&u| wing_surface_point(tip_x, u, true))
        .chain(
            us.iter()
                .rev()
                .map(|&u| wing_surface_point(tip_x, u, false)),
        )
        .collect();
    upper.polygon(&ring, Vec3::X * side);
}

fn build_wing_service_hardware(prims: &mut Vec<Wp3dMeshPrim>) {
    let mut anti_ice = MeshBuilder::new();
    let mut walkways = MeshBuilder::new();
    let mut fittings = MeshBuilder::new();

    let le_spans = [(72.0_f32, 160.0_f32), (214.0, 330.0), (384.0, 588.0)];
    let le_us: Vec<f32> = (0..=10)
        .map(|i| 0.095 * (i as f32 / 10.0).powi(2))
        .collect();
    for side in [-1.0_f32, 1.0] {
        for &(bl0, bl1) in &le_spans {
            let xs: Vec<f32> = (0..=8)
                .map(|i| side * bl_to_x(bl0 + (bl1 - bl0) * (i as f32 / 8.0)))
                .collect();
            for upper in [true, false] {
                let rows: Vec<Vec<Vec3>> = xs
                    .iter()
                    .map(|&x| {
                        le_us
                            .iter()
                            .map(|&u| {
                                wing_surface_point(x, u, upper)
                                    + Vec3::new(0.0, 0.0008, if upper { 0.0012 } else { -0.0012 })
                            })
                            .collect()
                    })
                    .collect();
                let inside_z = if upper { -12.0 } else { 12.0 };
                anti_ice.loft_open(&rows, Inside::Point(Vec3::new(0.0, -4.0, inside_z)));
            }
        }
        add_wing_walkway_and_caps(&mut walkways, &mut fittings, side);
    }

    prims.push(fixed(
        "/Wp3d/Wing/AntiIceBandsHardware",
        Wp3dPartRole::CabinExterior,
        DEICE_BOOT_GREY,
        anti_ice,
    ));
    prims.push(fixed(
        "/Wp3d/Wing/WalkwayStripsHardware",
        Wp3dPartRole::CabinExterior,
        ANTIGLARE_MATTE_BLACK,
        walkways,
    ));
    prims.push(fixed(
        "/Wp3d/Wing/ServiceHardware",
        Wp3dPartRole::CabinExterior,
        BARE_ALUMINUM,
        fittings,
    ));
}

fn add_wing_walkway_and_caps(walkways: &mut MeshBuilder, fittings: &mut MeshBuilder, side: f32) {
    let w_xs: Vec<f32> = (0..=6)
        .map(|i| side * bl_to_x(76.0 + 80.0 * (i as f32 / 6.0)))
        .collect();
    let w_rows: Vec<Vec<Vec3>> = w_xs
        .iter()
        .map(|&x| {
            [0.24_f32, 0.52]
                .into_iter()
                .map(|u| wing_surface_point(x, u, true) + Vec3::Z * 0.002)
                .collect()
        })
        .collect();
    walkways.loft_open(&w_rows, Inside::Point(Vec3::new(0.0, 0.0, -10.0)));

    for &(bl, u) in &[(130.0_f32, 0.34_f32), (275.0, 0.32), (435.0, 0.30)] {
        let p = wing_surface_point(side * bl_to_x(bl), u, true);
        fittings.tube(p - Vec3::Z * 0.004, p + Vec3::Z * 0.006, 0.055, 0.052, 18);
        fittings.tube(p + Vec3::Z * 0.006, p + Vec3::Z * 0.009, 0.038, 0.035, 16);
    }
    for &(bl, u) in &[(125.0_f32, 0.42_f32), (290.0, 0.40), (455.0, 0.38)] {
        let p = wing_surface_point(side * bl_to_x(bl), u, false);
        fittings.tube(
            p + Vec3::Z * 0.005,
            p - Vec3::Z * 0.065 - Vec3::Y * 0.025,
            0.011,
            0.006,
            10,
        );
    }
    let td = wing_surface_point(side * bl_to_x(495.0), 0.36, false);
    fittings.tube(td + Vec3::Z * 0.004, td - Vec3::Z * 0.045, 0.012, 0.010, 10);
    fittings.ellipsoid(td - Vec3::Z * 0.055, Vec3::new(0.028, 0.010, 0.024), 12, 8);
}

fn build_wingtip_lights(prims: &mut Vec<Wp3dMeshPrim>) {
    let mut housings = MeshBuilder::new();
    let mut red_lens = MeshBuilder::new();
    let mut green_lens = MeshBuilder::new();
    let mut strobes = MeshBuilder::new();

    for (side, is_port) in [(-1.0_f32, true), (1.0, false)] {
        let tip_x = side * bl_to_x(597.5);
        let fwd =
            wing_surface_point(tip_x, 0.14, true).lerp(wing_surface_point(tip_x, 0.14, false), 0.5);
        let aft =
            wing_surface_point(tip_x, 0.34, true).lerp(wing_surface_point(tip_x, 0.34, false), 0.5);
        housings.ellipsoid(
            fwd.lerp(aft, 0.5) + Vec3::X * (side * 0.015),
            Vec3::new(0.045, 0.22, 0.042),
            16,
            10,
        );
        let nav_pos = fwd + Vec3::new(side * 0.032, 0.04, 0.0);
        if is_port {
            red_lens.ellipsoid(nav_pos, Vec3::new(0.026, 0.055, 0.028), 14, 10);
        } else {
            green_lens.ellipsoid(nav_pos, Vec3::new(0.026, 0.055, 0.028), 14, 10);
        }
        strobes.ellipsoid(
            aft + Vec3::new(side * 0.032, -0.02, 0.0),
            Vec3::new(0.024, 0.048, 0.024),
            12,
            8,
        );
    }

    prims.push(fixed(
        "/Wp3d/Wing/NavLightHousingsHardware",
        Wp3dPartRole::CabinExterior,
        BARE_ALUMINUM,
        housings,
    ));
    prims.push(fixed(
        "/Wp3d/Wing/NavLightRed",
        Wp3dPartRole::BeaconLight,
        glowing([0.85, 0.06, 0.04], [1.8, 0.10, 0.05]),
        red_lens,
    ));
    prims.push(fixed(
        "/Wp3d/Wing/NavLightGreen",
        Wp3dPartRole::BeaconLight,
        glowing([0.06, 0.85, 0.25], [0.08, 1.8, 0.35]),
        green_lens,
    ));
    prims.push(fixed(
        "/Wp3d/Wing/WingtipStrobes",
        Wp3dPartRole::BeaconLight,
        glowing([0.95, 0.96, 1.0], [2.4, 2.5, 2.8]),
        strobes,
    ));
}
