//! Vertical fin skin, its concave dorsal fairing, rudder cove, rounded tip cap, and
//! leading-edge de-ice boot.
//!
//! NASA `548-HDBK-0001` fixes the straight-tapered fin above `WL 360`. Below that the
//! leading edge leaves the taper and sweeps forward in one concave curve to the cabin roof,
//! traced from `user_01` and `ext_14`.

use glam::Vec3;

use super::wing_empennage::{close_rib, cosine_us};
use crate::drawing::{
    RUDDER_HINGE_FS_IN, VTAIL_CAP_WL_IN, VTAIL_ROOT_WL_IN, VTAIL_TIP_THEO_WL_IN, fs_to_y, wl_to_z,
    y_to_fs,
};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, blend_joints, fixed};
use crate::stations::{
    DEICE_BOOT_GREY, NOAA_GULL_GREY, NOAA_WHITE, dorsal_curve, fin_leading_edge_fs, vtail_station,
    vtail_surface_point,
};

/// Chord fraction where the dorsal fairing meets the fin box (NACA maximum thickness, so
/// both skins share a flat tangent there).
const FAIRING_END_U: f32 = 0.30;
/// Waterline above which the fin follows its straight NASA leading edge.
const TAPER_START_WL_IN: f32 = 360.0;

/// Builds the fin, dorsal fairing, rudder cove, and leading-edge boot.
pub(super) fn vertical_fin_prims() -> Vec<Wp3dMeshPrim> {
    let us = cosine_us(24);
    let mut fin = MeshBuilder::new();
    let mut coves = MeshBuilder::new();
    let mut dorsal = MeshBuilder::new();
    let low_wls = fairing_waterlines();
    let high_wls = [TAPER_START_WL_IN, 372.0, 384.0, 396.0, VTAIL_TIP_THEO_WL_IN];
    for side in [-1.0_f32, 1.0] {
        let inside = Inside::Point(Vec3::new(-side * 8.0, -16.0, 4.0));
        // Columns run forward from the fin box so the texture rows start on one upright line.
        let mut fairing = skin_rows(&low_wls, &us, side, 0.0, FAIRING_END_U);
        fairing.iter_mut().for_each(|row| row.reverse());
        dorsal.loft_open(&fairing, inside);
        fin.loft_open(&skin_rows(&low_wls, &us, side, FAIRING_END_U, 1.0), inside);
        // Divided as below, so that the two halves of the fin meet point to point.
        for (u0, u1) in [(0.0, FAIRING_END_U), (FAIRING_END_U, 1.0)] {
            fin.loft_open(&skin_rows(&high_wls, &us, side, u0, u1), inside);
        }
    }
    build_rudder_cove(&mut coves);
    build_tip_cap(&mut fin, &cap_chord_us(&us));
    blend_joints(&mut [&mut fin, &mut dorsal]);
    vec![
        exterior("/Wp3d/Empennage/VerticalTail", NOAA_WHITE, fin),
        exterior(
            "/Wp3d/Empennage/VerticalTailCovesHardware",
            NOAA_GULL_GREY,
            coves,
        ),
        exterior("/Wp3d/Empennage/DorsalFin", NOAA_WHITE, dorsal),
        exterior(
            "/Wp3d/Empennage/FinBootHardware",
            DEICE_BOOT_GREY,
            build_leading_edge_boot(),
        ),
    ]
}

fn exterior(path: &str, material: crate::mesh::Wp3dMaterial, mesh: MeshBuilder) -> Wp3dMeshPrim {
    fixed(path, Wp3dPartRole::CabinExterior, material, mesh)
}

/// Waterlines of the fairing rows, spaced along the dorsal curve so its bend stays smooth.
fn fairing_waterlines() -> Vec<f32> {
    let steps = 36_usize;
    let mut wls = vec![VTAIL_ROOT_WL_IN];
    wls.extend((0..=steps).map(|i| {
        let [_, wl] = dorsal_curve(i as f32 / steps as f32);
        wl
    }));
    wls
}

/// The nose half of a cosine row keeps its fine spacing at the leading edge.
fn nose_spacing(t: f32) -> f32 {
    t * t * (2.0 - t)
}

/// Chord fractions of the tip cap: those of the fin below it, and on over the rudder.
fn cap_chord_us(us: &[f32]) -> Vec<f32> {
    let hinge_u = fin_hinge_u(wl_to_z(VTAIL_TIP_THEO_WL_IN));
    let from = |start: f32, end: f32| move |t: f32| start + (end - start) * t;
    let nose = us.iter().map(|&t| FAIRING_END_U * nose_spacing(t));
    let fin_box = us.iter().copied().map(from(FAIRING_END_U, hinge_u));
    let rudder = cosine_us(8).into_iter().map(from(hinge_u, 1.0));
    nose.chain(fin_box.skip(1)).chain(rudder.skip(1)).collect()
}

/// Skin rows between chord fractions `u0..u1` of the fixed fin, where `1.0` is the hinge line.
fn skin_rows(wls: &[f32], us: &[f32], side: f32, u0: f32, u1: f32) -> Vec<Vec<Vec3>> {
    wls.iter()
        .map(|&wl| {
            let hinge_u = fin_hinge_u(wl_to_z(wl));
            let end = if u1 >= 1.0 { hinge_u } else { u1 };
            us.iter()
                .map(|&t| {
                    let t = if u0 <= 0.0 { nose_spacing(t) } else { t };
                    fin_skin_point(wl, u0 + (end - u0) * t, side)
                })
                .collect()
        })
        .collect()
}

/// Point on the faired fin skin: the NACA section from `FAIRING_END_U` aft, and an elliptical
/// nose stretched forward to the as-built leading edge ahead of it.
pub(super) fn fin_skin_point(wl_in: f32, u: f32, side: f32) -> Vec3 {
    let z = wl_to_z(wl_in);
    let (le_y, ..) = vtail_station(z);
    let theoretical_fs = y_to_fs(le_y);
    let built_fs = fin_leading_edge_fs(wl_in);
    if u >= FAIRING_END_U || theoretical_fs - built_fs < 0.05 {
        return vtail_surface_point(z, u, side);
    }
    let shoulder = vtail_surface_point(z, FAIRING_END_U, side);
    let q = (u / FAIRING_END_U).clamp(0.0, 1.0);
    let fs = built_fs + (y_to_fs(shoulder.y) - built_fs) * q;
    let stretch = ((theoretical_fs - built_fs) / 60.0).clamp(0.0, 1.0);
    let nose = (1.0 - (1.0 - q) * (1.0 - q))
        .max(0.0)
        .powf(0.5 + 0.22 * stretch);
    Vec3::new(shoulder.x * nose, fs_to_y(fs), z)
}

/// Lateral half-thickness (metres) of the faired fin at `(fs_in, wl_in)`.
pub(super) fn fin_half_thickness_m(fs_in: f32, wl_in: f32) -> f32 {
    let z = wl_to_z(wl_in);
    let (le_y, te_y, _) = vtail_station(z);
    let shoulder_fs = y_to_fs(le_y + (te_y - le_y) * FAIRING_END_U);
    let built_fs = fin_leading_edge_fs(wl_in);
    let u = if fs_in < shoulder_fs {
        FAIRING_END_U * (fs_in - built_fs) / (shoulder_fs - built_fs).max(1.0)
    } else {
        (fs_in - y_to_fs(le_y)) / (y_to_fs(te_y) - y_to_fs(le_y)).max(1.0)
    };
    fin_skin_point(wl_in, u.clamp(0.0, 1.0), 1.0).x
}

fn build_rudder_cove(coves: &mut MeshBuilder) {
    let spar: Vec<Vec<Vec3>> = [VTAIL_ROOT_WL_IN, 235.0, 270.0, 308.0, 345.0, 380.0, 409.0]
        .iter()
        .map(|&wl| {
            let z = wl_to_z(wl);
            let h_u = fin_hinge_u(z);
            let p_l = vtail_surface_point(z, h_u, -1.0);
            let p_r = vtail_surface_point(z, h_u, 1.0);
            let mid = p_l.lerp(p_r, 0.5);
            let recess = Vec3::Y * 0.008;
            vec![mid.lerp(p_l, 0.84) + recess, mid.lerp(p_r, 0.84) + recess]
        })
        .collect();
    coves.loft_open(&spar, Inside::Point(Vec3::new(0.0, 10.0, 4.0)));
}

fn build_tip_cap(fin: &mut MeshBuilder, us: &[f32]) {
    let steps = 9_usize;
    let cap_wls: Vec<f32> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            VTAIL_TIP_THEO_WL_IN
                + (VTAIL_CAP_WL_IN - VTAIL_TIP_THEO_WL_IN) * (t * std::f32::consts::FRAC_PI_2).sin()
        })
        .collect();
    // The crown closes over an ellipse so the tip reads as a rolled edge, not a flat cut.
    let crown = |wl: f32| {
        let t = ((wl - 414.0) / (VTAIL_CAP_WL_IN - 414.0)).clamp(0.0, 1.0);
        (1.0 - t * t).max(0.0).sqrt().max(0.04)
    };
    let point = |wl: f32, u: f32, side: f32| {
        let p = vtail_surface_point(wl_to_z(wl), u, side);
        p.with_x(p.x * crown(wl))
    };
    for side in [-1.0_f32, 1.0] {
        let rows: Vec<Vec<Vec3>> = cap_wls
            .iter()
            .map(|&wl| us.iter().map(|&u| point(wl, u, side)).collect())
            .collect();
        fin.loft_open(&rows, Inside::Point(Vec3::new(-side * 8.0, -16.0, 6.0)));
    }
    // Both halves end a little short of each other along the top and the blunt trailing edge.
    let across = |wl: f32, u: f32| vec![point(wl, u, -1.0), point(wl, u, 1.0)];
    let top: Vec<Vec<Vec3>> = us.iter().map(|&u| across(VTAIL_CAP_WL_IN, u)).collect();
    fin.loft_open(&top, Inside::Point(Vec3::new(0.0, -16.0, 0.0)));
    // And a rib closes them underneath, where the rudder moves past.
    let hinge_u = fin_hinge_u(wl_to_z(VTAIL_TIP_THEO_WL_IN));
    let aft = || us.iter().filter(|&&u| u > hinge_u - 1e-4);
    let rib = aft().map(|&u| [-1.0, 1.0].map(|side| point(VTAIL_TIP_THEO_WL_IN, u, side)));
    close_rib(fin, rib, Vec3::NEG_Z);
    let trailing: Vec<Vec<Vec3>> = cap_wls.iter().map(|&wl| across(wl, 1.0)).collect();
    fin.loft_open(&trailing, Inside::Point(Vec3::new(0.0, 10.0, 4.0)));
}

/// Black-grey rubber boot wrapping the leading edge from the dorsal bend to the tip.
fn build_leading_edge_boot() -> MeshBuilder {
    let mut boot = MeshBuilder::new();
    let wrap_in = 4.2_f32;
    let mut wls: Vec<f32> = fairing_waterlines()
        .into_iter()
        .filter(|&wl| wl > 257.0)
        .collect();
    wls.extend([372.0, 384.0, 394.0, 402.0, 408.0]);
    for side in [-1.0_f32, 1.0] {
        let rows: Vec<Vec<Vec3>> = wls
            .iter()
            .map(|&wl| {
                let nose = fin_leading_edge_fs(wl);
                (0..=8)
                    .map(|i| {
                        let fs = nose + wrap_in * (i as f32 / 8.0).powi(2);
                        let half = fin_half_thickness_m(fs, wl);
                        Vec3::new(side * (half + 0.0012), fs_to_y(fs) + 0.0010, wl_to_z(wl))
                    })
                    .collect()
            })
            .collect();
        boot.loft_open(&rows, Inside::Point(Vec3::new(-side * 5.0, -16.0, 4.0)));
    }
    boot
}

fn fin_hinge_u(z: f32) -> f32 {
    let (le_y, te_y, _) = vtail_station(z);
    let le_fs = y_to_fs(le_y);
    let te_fs = y_to_fs(te_y);
    ((RUDDER_HINGE_FS_IN - le_fs) / (te_fs - le_fs).max(1.0)).clamp(0.45, 0.95)
}
