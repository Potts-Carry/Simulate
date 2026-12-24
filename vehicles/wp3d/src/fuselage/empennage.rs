//! Station-calibrated WP-3D horizontal tail (`42'10"`, `8.5 deg` dihedral, inverted
//! `NACA 23011` with elevator cutout) and tailplane leading-edge de-ice boots.

use glam::Vec3;

use super::fin::vertical_fin_prims;
use super::wing_empennage::{close_rib, close_trailing_edge, cosine_us};
use crate::drawing::{
    ELEVATOR_HINGE_FS_IN, ELEVATOR_INBOARD_BL_IN, HTAIL_SPAN_IN, bl_to_x, y_to_fs,
};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, blend_joints, fixed};
use crate::stations::{DEICE_BOOT_GREY, NOAA_GULL_GREY, htail_station, htail_surface_point};

/// Outboard end of the elevators, inches from the centreline.
const ELEVATOR_OUTBOARD_BL_IN: f32 = 256.8;

/// Builds the horizontal tail, vertical fin, dorsal fin fairing, coves, and tail anti-ice strips.
pub(crate) fn empennage_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(6);
    build_horizontal_tail(&mut prims);
    prims.extend(vertical_fin_prims());
    prims.push(build_tail_anti_ice_bands());
    prims
}

fn build_horizontal_tail(prims: &mut Vec<Wp3dMeshPrim>) {
    let us = cosine_us(24);
    let mut stab = MeshBuilder::new();
    let mut coves = MeshBuilder::new();

    let centre_xs = [
        bl_to_x(-ELEVATOR_INBOARD_BL_IN),
        0.0,
        bl_to_x(ELEVATOR_INBOARD_BL_IN),
    ];
    loft_htail_band(&mut stab, &centre_xs, &us, false);

    let bl_stops = [
        ELEVATOR_INBOARD_BL_IN,
        80.0,
        140.0,
        200.0,
        ELEVATOR_OUTBOARD_BL_IN,
    ];
    for side in [-1.0_f32, 1.0] {
        let xs: Vec<f32> = bl_stops.iter().map(|&bl| side * bl_to_x(bl)).collect();
        loft_htail_band(&mut stab, &xs, &us, true);
        let spar: Vec<Vec<Vec3>> = xs
            .iter()
            .map(|&x| {
                let h_u = htail_hinge_u(x);
                let hi = htail_surface_point(x, h_u, true);
                let lo = htail_surface_point(x, h_u, false);
                let mid = hi.lerp(lo, 0.5);
                let recess = Vec3::Y * 0.008;
                vec![mid.lerp(hi, 0.84) + recess, mid.lerp(lo, 0.84) + recess]
            })
            .collect();
        coves.loft_open(&spar, Inside::Point(Vec3::new(0.0, 10.0, 1.0)));
        cap_htail_tip(&mut stab, &us, side);
        close_beside_elevator(&mut stab, side * bl_to_x(ELEVATOR_INBOARD_BL_IN), &us, side);
        close_beside_elevator(
            &mut stab,
            side * bl_to_x(ELEVATOR_OUTBOARD_BL_IN),
            &us,
            -side,
        );
    }

    blend_joints(&mut [&mut stab]);
    prims.push(fixed(
        "/Wp3d/Empennage/HorizontalTail",
        Wp3dPartRole::CabinExterior,
        NOAA_GULL_GREY,
        stab,
    ));
    prims.push(fixed(
        "/Wp3d/Empennage/HorizontalTailCovesHardware",
        Wp3dPartRole::CabinExterior,
        NOAA_GULL_GREY,
        coves,
    ));
}

fn loft_htail_band(mesh: &mut MeshBuilder, xs: &[f32], us: &[f32], cut_at_hinge: bool) {
    for upper in [true, false] {
        let rows: Vec<Vec<Vec3>> = xs
            .iter()
            .map(|&x| {
                htail_chord_us(x, us, cut_at_hinge)
                    .into_iter()
                    .map(|u| htail_surface_point(x, u, upper))
                    .collect()
            })
            .collect();
        mesh.loft_open(
            &rows,
            Inside::Point(Vec3::new(0.0, -16.0, if upper { -10.0 } else { 10.0 })),
        );
    }
    if !cut_at_hinge {
        close_trailing_edge(mesh, xs, htail_surface_point);
    }
}

/// Rib closing the fixed tail aft of the hinge line at `x`, where the elevator moves past it.
fn close_beside_elevator(stab: &mut MeshBuilder, x: f32, us: &[f32], out_sign: f32) {
    let aft: Vec<f32> = htail_chord_us(x, us, false)
        .into_iter()
        .skip(us.len().saturating_sub(1))
        .collect();
    let rib = aft
        .iter()
        .map(|&u| [true, false].map(|upper| htail_surface_point(x, u, upper)));
    close_rib(stab, rib, Vec3::X * out_sign);
}

fn cap_htail_tip(stab: &mut MeshBuilder, us: &[f32], side: f32) {
    let half_span_in = 0.5 * HTAIL_SPAN_IN;
    let tip_xs: Vec<f32> = [ELEVATOR_OUTBOARD_BL_IN, 256.9, half_span_in]
        .iter()
        .map(|&bl| side * bl_to_x(bl))
        .collect();
    loft_htail_band(stab, &tip_xs, us, false);
    let tip_x = side * bl_to_x(half_span_in);
    let tip_us = htail_chord_us(tip_x, us, false);
    let tip_ring: Vec<Vec3> = tip_us
        .iter()
        .map(|&u| htail_surface_point(tip_x, u, true))
        .chain(
            tip_us
                .iter()
                .rev()
                .map(|&u| htail_surface_point(tip_x, u, false)),
        )
        .collect();
    stab.polygon(&tip_ring, Vec3::X * side);
}

/// Chord fractions at `x`: `us` as far as the elevator hinge line, and unless the panel is cut
/// there, on to the trailing edge. Neighbouring panels so meet point to point.
fn htail_chord_us(x: f32, us: &[f32], cut_at_hinge: bool) -> Vec<f32> {
    let hinge_u = htail_hinge_u(x);
    let mut chord: Vec<f32> = us.iter().map(|&t| t * hinge_u).collect();
    if !cut_at_hinge {
        let aft = cosine_us(8);
        chord.extend(aft.iter().skip(1).map(|t| hinge_u + (1.0 - hinge_u) * t));
    }
    chord
}

fn htail_hinge_u(x: f32) -> f32 {
    let (le_y, te_y, ..) = htail_station(x);
    let le_fs = y_to_fs(le_y);
    let te_fs = y_to_fs(te_y);
    ((ELEVATOR_HINGE_FS_IN - le_fs) / (te_fs - le_fs).max(1.0)).clamp(0.4, 0.95)
}

fn build_tail_anti_ice_bands() -> Wp3dMeshPrim {
    let mut anti_ice = MeshBuilder::new();
    let le_us: Vec<f32> = (0..=8).map(|i| 0.10 * (i as f32 / 8.0).powi(2)).collect();
    for side in [-1.0_f32, 1.0] {
        let xs: Vec<f32> = (0..=8)
            .map(|i| side * bl_to_x(36.0 + 216.0 * (i as f32 / 8.0)))
            .collect();
        for upper in [true, false] {
            let rows: Vec<Vec<Vec3>> = xs
                .iter()
                .map(|&x| {
                    le_us
                        .iter()
                        .map(|&u| {
                            htail_surface_point(x, u, upper)
                                + Vec3::new(0.0, 0.0008, if upper { 0.0012 } else { -0.0012 })
                        })
                        .collect()
                })
                .collect();
            let inside_z = if upper { -10.0 } else { 10.0 };
            anti_ice.loft_open(&rows, Inside::Point(Vec3::new(0.0, -16.0, inside_z)));
        }
    }
    fixed(
        "/Wp3d/Empennage/AntiIceBandsHardware",
        Wp3dPartRole::CabinExterior,
        DEICE_BOOT_GREY,
        anti_ice,
    )
}
