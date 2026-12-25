//! Station-calibrated WP-3D fuselage shell loft (`FS 105..1240`) with true geometric
//! cutouts for all 5 wraparound cockpit windshield panes, 2 eyebrow windows, 16 asymmetric
//! cabin windows/bubbles/portholes, and the ventral nose-gear wheel bay, plus the gloss
//! black nose weather radome, anti-glare deck, and sculpted port plug entry door recess.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use super::cutouts::{triangulate_curved_patch, triangulate_polygon_patch};
use super::doors::entry_door_hardware;
use super::windshield_spec::{
    CHEATLINE_THETA, EYEBROW_SPECS, NOSE_BAY_FS_IN, NOSE_BAY_HALF_BL_IN, TDR_COLLAR_FS,
    WINDOW_BAND_TOP_THETA, WINDSHIELD_AFT_FS, WINDSHIELD_PILLARS, belly_theta_for_bl,
    cabin_window_loop, eyebrow_window_loop, header_fs_at_theta, nose_radome_aft_fs,
    sculpted_fuselage_normal, sculpted_fuselage_point, side_windows, sill_fs_at_theta,
};
use crate::cabin_contract::COCKPIT_AFT_BULKHEAD_FS_IN;
use crate::drawing::{NOSE_APEX_FS_IN, fs_to_y, wl_to_z, y_to_fs};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed, stitch};
use crate::stations::{
    ANTIGLARE_MATTE_BLACK, NOAA_GULL_GREY, NOAA_WHITE, RADOME_GLOSS_BLACK, interpolate_fuselage,
};

/// Builds the fuselage exterior shell, nose weather radome, anti-glare panel, and door recess.
pub(crate) fn shell_prims() -> Vec<Wp3dMeshPrim> {
    let mut upper = MeshBuilder::new();
    let mut lower = MeshBuilder::new();

    build_upper_hull(&mut upper);
    build_lower_belly_with_nose_bay(&mut lower);
    let mut antiglare = nose_antiglare_deck();
    let radome_rings = radome_rings();
    let mut radome = MeshBuilder::new();
    let inner_ref = Vec3::new(0.0, fs_to_y(148.0), wl_to_z(132.0));
    radome.loft(&radome_rings, false, Inside::Point(inner_ref));
    stitch(&mut [&mut upper, &mut lower, &mut antiglare, &mut radome]);
    if let Some(aft) = radome_rings.last() {
        radome.polygon(aft, Vec3::NEG_Y);
    }

    vec![
        fixed(
            "/Wp3d/Radome/NoseCband",
            Wp3dPartRole::CabinExterior,
            RADOME_GLOSS_BLACK,
            radome,
        ),
        fixed(
            "/Wp3d/Fuselage/NoseAntiGlare",
            Wp3dPartRole::NoseCowling,
            ANTIGLARE_MATTE_BLACK,
            antiglare,
        ),
        fixed(
            "/Wp3d/Fuselage/UpperWhite",
            Wp3dPartRole::CabinExterior,
            NOAA_WHITE,
            upper,
        ),
        fixed(
            "/Wp3d/Fuselage/LowerGrey",
            Wp3dPartRole::CabinExterior,
            NOAA_GULL_GREY,
            lower,
        ),
        entry_door_hardware(),
    ]
}

fn build_upper_hull(upper: &mut MeshBuilder) {
    build_forward_hull_below_sill(upper);
    build_cockpit_roof_with_eyebrows(upper);
    build_crown_barrel_and_aft(upper);
    build_window_band(upper, -1.0);
    build_window_band(upper, 1.0);
}

/// Inner lining of the flight deck's walls and roof between the two bulkheads, `inset_m` inside
/// the skin and open at the same windows.
pub(crate) fn flight_deck_lining(inset_m: f32) -> MeshBuilder {
    let mut hull = MeshBuilder::new();
    build_upper_hull(&mut hull);
    let ends = [COCKPIT_AFT_BULKHEAD_FS_IN, nose_radome_aft_fs(0.0)].map(fs_to_y);
    hull.lining(inset_m, ends, |p| {
        let centre = wl_to_z(interpolate_fuselage(y_to_fs(p.y)).center_wl_in);
        -Vec3::new(p.x, 0.0, p.z - centre).normalize_or(Vec3::Z)
    })
}

fn radome_rings() -> Vec<Vec<Vec3>> {
    let segs = 64_usize;
    // Share of the way from the apex to the slanted aft edge, close together at the blunt apex.
    let shares: Vec<f32> = (0..=20)
        .map(|i| {
            let t = i as f32 / 20.0;
            1.0 - (0.5 * PI * (1.0 - t)).cos()
        })
        .collect();
    shares
        .iter()
        .map(|&share| {
            (0..segs)
                .map(|j| {
                    let th = -PI + TAU * j as f32 / segs as f32;
                    let fs = NOSE_APEX_FS_IN + (nose_radome_aft_fs(th) - NOSE_APEX_FS_IN) * share;
                    sculpted_fuselage_point(fs, th)
                })
                .collect()
        })
        .collect()
}

fn nose_antiglare_deck() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let [_, main_port, _, _, main_stbd, _] = WINDSHIELD_PILLARS;
    let th_lo = main_port.sill.1;
    let th_hi = main_stbd.sill.1;
    let cols = 28_usize;
    let rows_n = 10_usize;
    let rows: Vec<Vec<Vec3>> = (0..=rows_n)
        .map(|r| {
            let v = r as f32 / rows_n as f32;
            (0..=cols)
                .map(|c| {
                    let th = th_lo + (th_hi - th_lo) * (c as f32 / cols as f32);
                    let fs_end = sill_fs_at_theta(th);
                    let fs0 = nose_radome_aft_fs(th);
                    let fs = fs0 + (fs_end - fs0) * v;
                    sculpted_fuselage_point(fs, th)
                })
                .collect()
        })
        .collect();
    mesh.loft_open(
        &rows,
        Inside::Point(Vec3::new(0.0, fs_to_y(175.0), wl_to_z(125.0))),
    );
    mesh
}

fn build_forward_hull_below_sill(mesh: &mut MeshBuilder) {
    let [side_port, main_port, _, _, main_stbd, side_stbd] = WINDSHIELD_PILLARS;
    let sill_lo = side_port.sill.1;
    let ag_lo = main_port.sill.1;
    let ag_hi = main_stbd.sill.1;
    let sill_hi = side_stbd.sill.1;
    let inside = Inside::Point(Vec3::new(0.0, fs_to_y(190.0), wl_to_z(130.0)));

    // Port & starboard cheeks ahead of the side windshields (disjoint from NoseAntiGlare: zero z-fighting!).
    let cols = 12_usize;
    let steps = 10_usize;
    for (th0, th1) in [(sill_lo, ag_lo), (ag_hi, sill_hi)] {
        let nose_rows: Vec<Vec<Vec3>> = (0..=steps)
            .map(|r| {
                let v = r as f32 / steps as f32;
                (0..=cols)
                    .map(|c| {
                        let th = th0 + (th1 - th0) * (c as f32 / cols as f32);
                        let fs_end = sill_fs_at_theta(th);
                        let fs0 = nose_radome_aft_fs(th);
                        let fs = fs0 + (fs_end - fs0) * v;
                        sculpted_fuselage_point(fs, th)
                    })
                    .collect()
            })
            .collect();
        mesh.loft_open(&nose_rows, inside);
    }

    // Lower cockpit side cheeks between the DV sill angle and the cheatline (radome edge to FS 240).
    for (th0, th1) in [(-CHEATLINE_THETA, sill_lo), (sill_hi, CHEATLINE_THETA)] {
        let cheek_rows: Vec<Vec<Vec3>> = (0..=10)
            .map(|r| {
                let v = r as f32 / 10.0;
                (0..=8)
                    .map(|c| {
                        let th = th0 + (th1 - th0) * (c as f32 / 8.0);
                        let fs0 = nose_radome_aft_fs(th);
                        let fs = fs0 + (WINDSHIELD_AFT_FS - fs0) * v;
                        sculpted_fuselage_point(fs, th)
                    })
                    .collect()
            })
            .collect();
        mesh.loft_open(&cheek_rows, inside);
    }
}

fn build_cockpit_roof_with_eyebrows(mesh: &mut MeshBuilder) {
    let th_lo = -WINDOW_BAND_TOP_THETA;
    let th_hi = WINDOW_BAND_TOP_THETA;
    let mut outer: Vec<Vec2> = Vec::with_capacity(64);

    // Front edge follows the 5-pane windshield header polyline (port to starboard),
    // ending at `(WINDSHIELD_AFT_FS, th_hi)` and starting at `(WINDSHIELD_AFT_FS, th_lo)`.
    let front_steps = 36_usize;
    for i in 0..=front_steps {
        let th = th_lo + (th_hi - th_lo) * (i as f32 / front_steps as f32);
        outer.push(Vec2::new(header_fs_at_theta(th), th));
    }
    // Optional starboard side if header ends ahead of WINDSHIELD_AFT_FS.
    let fs_r0 = header_fs_at_theta(th_hi);
    if (WINDSHIELD_AFT_FS - fs_r0).abs() > 0.25 {
        for i in 1..6 {
            let t = i as f32 / 6.0;
            outer.push(Vec2::new(fs_r0 + (WINDSHIELD_AFT_FS - fs_r0) * t, th_hi));
        }
        outer.push(Vec2::new(WINDSHIELD_AFT_FS, th_hi));
    }
    // Aft edge at FS 218 matching the crown loft columns (strictly interior to avoid duplicate corners).
    let aft_steps = 24_usize;
    for i in 1..aft_steps {
        let th = th_hi + (th_lo - th_hi) * (i as f32 / aft_steps as f32);
        outer.push(Vec2::new(WINDSHIELD_AFT_FS, th));
    }
    // Optional port side if header ends ahead of WINDSHIELD_AFT_FS.
    let fs_l0 = header_fs_at_theta(th_lo);
    if (WINDSHIELD_AFT_FS - fs_l0).abs() > 0.25 {
        outer.push(Vec2::new(WINDSHIELD_AFT_FS, th_lo));
        for i in 1..6 {
            let t = i as f32 / 6.0;
            outer.push(Vec2::new(
                WINDSHIELD_AFT_FS + (fs_l0 - WINDSHIELD_AFT_FS) * t,
                th_lo,
            ));
        }
    }

    let holes: Vec<Vec<Vec2>> = EYEBROW_SPECS
        .iter()
        .map(|&spec| eyebrow_window_loop(spec, 0.0, 0.0))
        .collect();

    triangulate_polygon_patch(
        mesh,
        &outer,
        &holes,
        &sculpted_fuselage_point,
        &sculpted_fuselage_normal,
    );
}

fn build_crown_barrel_and_aft(mesh: &mut MeshBuilder) {
    let stations = barrel_and_aft_stations();
    let cols = 24_usize;
    let rows: Vec<Vec<Vec3>> = stations
        .iter()
        .map(|&fs| {
            (0..=cols)
                .map(|c| {
                    let th = -WINDOW_BAND_TOP_THETA
                        + 2.0 * WINDOW_BAND_TOP_THETA * (c as f32 / cols as f32);
                    sculpted_fuselage_point(fs, th)
                })
                .collect()
        })
        .collect();
    mesh.loft_open(&rows, Inside::Point(Vec3::new(0.0, 0.0, wl_to_z(135.0))));
}

fn build_window_band(mesh: &mut MeshBuilder, side: f32) {
    let (th0, th1) = if side < 0.0 {
        (-CHEATLINE_THETA, -WINDOW_BAND_TOP_THETA)
    } else {
        (WINDOW_BAND_TOP_THETA, CHEATLINE_THETA)
    };
    let th_steps = 12_usize;
    let windows = side_windows(side);
    let mut cursor = WINDSHIELD_AFT_FS;
    let inside = Inside::Point(Vec3::new(0.0, 0.0, wl_to_z(150.0)));

    for &win in windows {
        let margin = 5.5_f32;
        let patch_lo = (win.fs_in - 0.5 * win.width_in - margin).max(cursor + 1.0);
        let patch_hi = (win.fs_in + 0.5 * win.width_in + margin).min(TDR_COLLAR_FS - 5.0);
        loft_side_strip(mesh, cursor, patch_lo, th0, th1, th_steps, inside);

        let hole = cabin_window_loop(win, side, 0.0);
        triangulate_curved_patch(
            mesh,
            (patch_lo, patch_hi),
            (th0, th1),
            8,
            th_steps,
            &[hole],
            &sculpted_fuselage_point,
            &sculpted_fuselage_normal,
        );
        cursor = patch_hi;
    }
    loft_side_strip(mesh, cursor, TDR_COLLAR_FS, th0, th1, th_steps, inside);
}

fn loft_side_strip(
    mesh: &mut MeshBuilder,
    fs0: f32,
    fs1: f32,
    th0: f32,
    th1: f32,
    th_steps: usize,
    inside: Inside,
) {
    if fs1 - fs0 < 0.25 {
        return;
    }
    let steps = ((fs1 - fs0) / 36.0).ceil().clamp(2.0, 14.0) as usize;
    let mut stations: Vec<f32> = (0..=steps)
        .map(|r| fs0 + (fs1 - fs0) * (r as f32 / steps as f32))
        .collect();
    // The flight-deck lining is cut from this skin at the bulkhead.
    if (fs0 + 0.5..fs1 - 0.5).contains(&COCKPIT_AFT_BULKHEAD_FS_IN) {
        stations.push(COCKPIT_AFT_BULKHEAD_FS_IN);
        stations.sort_by(f32::total_cmp);
    }
    let rows: Vec<Vec<Vec3>> = stations
        .into_iter()
        .map(|fs| {
            (0..=th_steps)
                .map(|c| {
                    let th = th0 + (th1 - th0) * (c as f32 / th_steps as f32);
                    sculpted_fuselage_point(fs, th)
                })
                .collect()
        })
        .collect();
    mesh.loft_open(&rows, inside);
}

/// Fuselage stations of the belly skin aft of the nose gear bay, inches.
const AFT_BELLY_STATIONS_FS: [f32; 20] = [
    NOSE_BAY_FS_IN.1,
    295.0,
    318.0,
    340.0,
    420.0,
    510.0,
    571.2,
    695.1,
    780.0,
    880.0,
    915.0,
    950.0,
    990.0,
    1030.0,
    1075.0,
    1117.0,
    1152.0,
    1185.8,
    1214.0,
    TDR_COLLAR_FS,
];

fn build_lower_belly_with_nose_bay(mesh: &mut MeshBuilder) {
    let (bay_fwd, bay_aft) = NOSE_BAY_FS_IN;
    let th_start = CHEATLINE_THETA;
    let th_end = TAU - CHEATLINE_THETA;
    let cols = 28_usize;
    let inside = Inside::Point(Vec3::new(0.0, 0.0, wl_to_z(175.0)));

    // Forward belly ahead of nose gear bay (radome edge to FS 195).
    loft_belly_band(
        mesh,
        &nose_radome_aft_fs,
        bay_fwd,
        th_start,
        th_end,
        cols,
        inside,
    );

    // Port & starboard belly strips flanking the true ventral nose gear bay (FS 195..272).
    let bay_steps = 10_usize;
    let side_cols = 8_usize;
    for is_starboard in [true, false] {
        let rows: Vec<Vec<Vec3>> = (0..=bay_steps)
            .map(|r| {
                let fs = bay_fwd + (bay_aft - bay_fwd) * (r as f32 / bay_steps as f32);
                let bay_th = if is_starboard {
                    belly_theta_for_bl(fs, NOSE_BAY_HALF_BL_IN)
                } else {
                    TAU + belly_theta_for_bl(fs, -NOSE_BAY_HALF_BL_IN)
                };
                let (a, b) = if is_starboard {
                    (th_start, bay_th)
                } else {
                    (bay_th, th_end)
                };
                (0..=side_cols)
                    .map(|c| {
                        let th = a + (b - a) * (c as f32 / side_cols as f32);
                        sculpted_fuselage_point(fs, th)
                    })
                    .collect()
            })
            .collect();
        mesh.loft_open(&rows, inside);
    }

    // Aft belly behind nose gear bay (FS 272..1240).
    let aft_rows: Vec<Vec<Vec3>> = AFT_BELLY_STATIONS_FS
        .iter()
        .map(|&fs| {
            (0..=cols)
                .map(|c| {
                    let th = th_start + (th_end - th_start) * (c as f32 / cols as f32);
                    sculpted_fuselage_point(fs, th)
                })
                .collect()
        })
        .collect();
    mesh.loft_open(&aft_rows, inside);
}

fn loft_belly_band(
    mesh: &mut MeshBuilder,
    fore_fs: &dyn Fn(f32) -> f32,
    fs1: f32,
    th0: f32,
    th1: f32,
    cols: usize,
    inside: Inside,
) {
    let steps = 8_usize;
    let rows: Vec<Vec<Vec3>> = (0..=steps)
        .map(|r| {
            let v = r as f32 / steps as f32;
            (0..=cols)
                .map(|c| {
                    let th = th0 + (th1 - th0) * (c as f32 / cols as f32);
                    let fs0 = fore_fs(th);
                    let fs = fs0 + (fs1 - fs0) * v;
                    sculpted_fuselage_point(fs, th)
                })
                .collect()
        })
        .collect();
    mesh.loft_open(&rows, inside);
}

fn barrel_and_aft_stations() -> Vec<f32> {
    vec![
        WINDSHIELD_AFT_FS,
        255.0,
        275.0,
        COCKPIT_AFT_BULKHEAD_FS_IN,
        310.0,
        340.0,
        420.0,
        500.0,
        571.2,
        695.1,
        780.0,
        880.0,
        915.0,
        950.0,
        990.0,
        1030.0,
        1075.0,
        1117.0,
        1152.0,
        1185.8,
        1214.0,
        TDR_COLLAR_FS,
    ]
}
