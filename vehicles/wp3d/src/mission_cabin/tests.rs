//! Geometric, window-cutout, aisle-clearance, artwork-binding, and envelope tests
//! for the WP-3D scientific mission cabin (`FS 295..1117`).

use std::collections::HashSet;

use glam::Vec3;

use crate::cabin_contract::{CABIN_FLOOR_WL_IN, COCKPIT_AFT_BULKHEAD_FS_IN};
use crate::drawing::{x_to_bl, y_to_fs, z_to_wl};
use crate::mesh::{Wp3dMeshPrim, Wp3dPartRole};
use crate::stations::{PORT_CABIN_WINDOWS, STARBOARD_CABIN_WINDOWS, WindowAperture};
use crate::tests::assert_inside_skin;

use super::mission_cabin_prims;

fn world_positions(prim: &Wp3dMeshPrim) -> Vec<Vec3> {
    prim.vertices
        .iter()
        .map(|v| {
            prim.rest_to_aircraft
                .transform_point3(Vec3::from_array(v.position).as_dvec3())
                .as_vec3()
        })
        .collect()
}

fn point_inside_window(fs: f32, wl: f32, w: &WindowAperture) -> bool {
    let dx = (fs - w.fs_in) / (0.5 * w.width_in);
    let dz = (wl - w.wl_in) / (0.5 * w.height_in);
    if w.oval {
        dx * dx + dz * dz < 0.92
    } else {
        // The corners are rounded, so test against a superellipse rather than the full box.
        dx.powi(4) + dz.powi(4) < 0.92_f32.powi(4)
    }
}

#[test]
fn all_prims_are_valid_unique_and_inside_fuselage_envelope() {
    let prims = mission_cabin_prims();
    assert!(
        prims.len() >= 45,
        "expected richly detailed mission cabin prims, got {}",
        prims.len()
    );
    let mut paths = HashSet::new();
    for prim in &prims {
        assert!(
            paths.insert(prim.prim_path.clone()),
            "duplicate prim path: {}",
            prim.prim_path
        );
        assert!(
            !prim.vertices.is_empty() && !prim.indices.is_empty(),
            "empty mesh in {}",
            prim.prim_path
        );
        assert_eq!(
            prim.indices.len() % 3,
            0,
            "non-triangle indices in {}",
            prim.prim_path
        );
        for &idx in &prim.indices {
            assert!(
                (idx as usize) < prim.vertices.len(),
                "out-of-bounds index in {}",
                prim.prim_path
            );
        }
    }
    assert_inside_skin(&prims);
}

/// Every window aft of the cockpit bulkhead, with its side (`-1` port, `+1` starboard).
fn mission_cabin_windows() -> Vec<(f32, &'static WindowAperture)> {
    let sides = [
        (-1.0_f32, PORT_CABIN_WINDOWS.iter()),
        (1.0, STARBOARD_CABIN_WINDOWS.iter()),
    ];
    sides
        .into_iter()
        .flat_map(|(side, windows)| windows.map(move |w| (side, w)))
        .filter(|(_, w)| w.fs_in >= COCKPIT_AFT_BULKHEAD_FS_IN)
        .collect()
}

#[test]
fn cabin_liner_and_equipment_never_occlude_any_cabin_window_or_bubble_dome() {
    let prims = mission_cabin_prims();
    let liners: Vec<&Wp3dMeshPrim> = ["QuiltedBlankets", "WallPanels"]
        .into_iter()
        .map(|name| {
            let path = format!("/Wp3d/MissionCabin/Liner/{name}");
            prims
                .iter()
                .find(|p| p.prim_path == path)
                .expect("liner prim present")
        })
        .collect();

    let all_windows = mission_cabin_windows();
    assert_eq!(
        all_windows.len(),
        15,
        "8 port + 7 starboard mission-cabin windows"
    );

    for [a, b, c] in liners.into_iter().flat_map(|liner| {
        let verts = world_positions(liner);
        let corners = |t: &[u32; 3]| t.map(|i| verts[i as usize]);
        let triangles = liner.indices.as_chunks::<3>().0;
        triangles.iter().map(corners).collect::<Vec<_>>()
    }) {
        // Test centroid and three edge midpoints of every liner triangle.
        let samples = [
            (a + b + c) / 3.0,
            (a + b) * 0.5,
            (b + c) * 0.5,
            (c + a) * 0.5,
        ];
        for s in samples {
            let fs = y_to_fs(s.y);
            let bl = x_to_bl(s.x);
            let wl = z_to_wl(s.z);
            for &(side, w) in &all_windows {
                if bl.signum() == side && bl.abs() > 45.0 {
                    assert!(
                        !point_inside_window(fs, wl, w),
                        "liner triangle occludes {} at FS={fs:.1} WL={wl:.1}",
                        w.id
                    );
                }
            }
        }
    }

    // Verify no solid equipment rack OR structural ring frame blocks any cabin window near the sidewall.
    for prim in prims.iter().filter(|p| {
        ["/Seats/", "/Liner/", "/Windows/", "/Exits/", "/Door/"]
            .iter()
            .all(|own| !p.prim_path.contains(own))
            && p.role == Wp3dPartRole::CabinInterior
    }) {
        for p in world_positions(prim) {
            let fs = y_to_fs(p.y);
            let bl = x_to_bl(p.x);
            let wl = z_to_wl(p.z);
            for &(side, w) in &all_windows {
                if bl.signum() == side && bl.abs() > 45.0 {
                    assert!(
                        !point_inside_window(fs, wl, w),
                        "prim {} blocks window {} at FS={fs:.1} BL={bl:.1} WL={wl:.1}",
                        prim.prim_path,
                        w.id
                    );
                }
            }
        }
    }
}

#[test]
fn all_scientific_display_screens_clear_their_backing_cabinets() {
    let prims = mission_cabin_prims();
    // Every rack-mounted DisplaySurface quad must sit strictly aft (larger FS) of its vertical
    // backing hood/rack. What lies on a laptop lid or a clipboard has a check of its own
    // (`loose_prints_lie_clear_of_the_lid_or_board_behind_them`).
    let loose = ["/laptop_chart/print", "/flight_level_log/print"];
    let expected_min_fs: &[(&str, f32)] = &[
        ("/FlightDirector/", 318.0),
        ("/RadarScientist/", 402.0),
        ("/AvapsDropsonde/", 735.0),
    ];
    for prim in prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::DisplaySurface)
        .filter(|p| !loose.iter().any(|end| p.prim_path.ends_with(end)))
    {
        let min_fs = expected_min_fs
            .iter()
            .find_map(|&(needle, fs)| prim.prim_path.contains(needle).then_some(fs))
            .expect("display belongs to a known mission workstation");
        for p in world_positions(prim) {
            let fs = y_to_fs(p.y);
            assert!(
                fs >= min_fs,
                "display {} corner clips backing cabinet at FS={fs:.2} (min required {min_fs:.2})",
                prim.prim_path
            );
        }
    }
}

#[test]
fn center_walkway_aisle_is_unobstructed_from_cockpit_to_dropsonde_station() {
    let prims = mission_cabin_prims();
    for prim in &prims {
        if prim.prim_path.contains("/Floor/")
            || prim.prim_path.contains("/Ceiling/")
            || prim.prim_path.contains("/Liner/")
            || prim.prim_path.contains("/Structure/")
        {
            continue;
        }
        for p in world_positions(prim) {
            let fs = y_to_fs(p.y);
            let bl = x_to_bl(p.x);
            let wl = z_to_wl(p.z);
            let in_aisle = (296.0..=845.0).contains(&fs)
                && bl.abs() < 12.0
                && (CABIN_FLOOR_WL_IN + 1.5..=196.0).contains(&wl);
            assert!(
                !in_aisle,
                "{} intrudes into center aisle at FS={fs:.1} BL={bl:.1} WL={wl:.1}",
                prim.prim_path
            );
        }
    }
}

#[test]
fn all_four_scientific_display_keys_and_cover_glass_rules_hold() {
    let prims = mission_cabin_prims();
    let display_paths: Vec<&str> = prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::DisplaySurface)
        .map(|p| p.prim_path.as_str())
        .collect();
    for key in [
        "flight_director_profile",
        "weather_radar_ppi",
        "doppler_tdr_console",
        "avaps_dropsonde_display",
    ] {
        let needle = format!("/{key}/print");
        assert!(
            display_paths.iter().any(|p| p.ends_with(&needle)),
            "missing DisplaySurface bound to fixed artwork key {key}"
        );
    }

    // Every CabinGlass prim inside the mission cabin MUST contain "CoverGlass" so rain never renders indoors.
    let glass_prims: Vec<&Wp3dMeshPrim> = prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::CabinGlass)
        .collect();
    assert!(
        glass_prims.len() >= 6,
        "expected monitor CoverGlass prims, got {}",
        glass_prims.len()
    );
    for g in glass_prims {
        assert!(
            g.prim_path.contains("CoverGlass"),
            "interior glass prim {} missing CoverGlass token",
            g.prim_path
        );
    }
}
