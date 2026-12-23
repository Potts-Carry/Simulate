//! End-to-end verification of [`Wp3dSkin`] constructed against the full built WP-3D mesh
//! (`wp3d_mesh_prims`) for both classic NOAA liveries (`N43RF` "Miss Piggy" primary and
//! `N42RF` "Kermit" secondary).

use glam::Vec3;

use crate::drawing::{RUDDER_HINGE_FS_IN, station_to_m};
use crate::stations::NACELLE_SPECS;
use crate::{
    MarkingKind, SkinPaint, SkinQuery, Wp3dLivery, Wp3dPartRole, Wp3dSkin, wp3d_mesh_prims,
};

fn query(skin: &Wp3dSkin, part: &str, fs: f32, bl: f32, wl: f32, normal: Vec3) -> SkinPaint {
    skin.sample(&SkinQuery {
        part,
        position: station_to_m(fs, bl, wl),
        normal,
        tangent: Vec3::NEG_Y,
        bitangent: Vec3::Z,
        sky: 1.0,
        footprint_m: 0.004,
    })
}

#[test]
fn wp3d_skin_constructs_against_full_mesh_and_classifies_paints_cleanly() {
    let prims = wp3d_mesh_prims();
    let n43 = Wp3dSkin::for_livery(&prims, Wp3dLivery::N43rf).unwrap_or_else(|e| panic!("{e}"));
    let n42 = Wp3dSkin::for_livery(&prims, Wp3dLivery::N42rf).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(n43.livery(), Wp3dLivery::N43rf);
    assert_eq!(n42.livery(), Wp3dLivery::N42rf);

    // Painted exterior skins include fuselage, wings, empennage, nacelles, radomes, probes, gear doors.
    let painted_count = prims
        .iter()
        .filter(|p| Wp3dSkin::paints(&p.prim_path))
        .count();
    assert!(
        painted_count >= 35,
        "expected >= 35 skin-painted exterior prims, got {painted_count}"
    );

    // Interior, glazing, propeller discs, display surfaces, and pilot figure are never skin-baked.
    for prim in &prims {
        let excluded_role = matches!(
            prim.role,
            Wp3dPartRole::CabinInterior
                | Wp3dPartRole::CabinGlass
                | Wp3dPartRole::DisplaySurface
                | Wp3dPartRole::CockpitControl
                | Wp3dPartRole::PilotFigure
                | Wp3dPartRole::PropellerDisc
        );
        if excluded_role {
            assert!(
                !Wp3dSkin::paints(&prim.prim_path),
                "non-skin role {:?} unexpectedly painted: {}",
                prim.role,
                prim.prim_path
            );
        }
    }

    // Both liveries expose all 6 classic marking categories via marking_sites().
    for skin in [&n43, &n42] {
        let sites = skin.marking_sites();
        for kind in [
            MarkingKind::FuselageTitle,
            MarkingKind::NationalFlag,
            MarkingKind::NoaaEmblem,
            MarkingKind::TailRegistration,
            MarkingKind::CharacterArt,
            MarkingKind::MissionMarks,
        ] {
            assert!(
                sites.iter().any(|s| s.kind == kind),
                "missing marking site {kind:?} on {:?}",
                skin.livery()
            );
        }
    }
}

#[test]
fn classic_noaa_scheme_cheatline_titles_flags_and_emblems_hold_on_built_mesh() {
    let prims = wp3d_mesh_prims();
    let n43 = Wp3dSkin::for_livery(&prims, Wp3dLivery::N43rf).unwrap_or_else(|e| panic!("{e}"));

    // Classic gloss white upper hull & gull-grey lower belly on real prim path `/Wp3d/Fuselage/UpperWhite`.
    let upper = query(
        &n43,
        "/Wp3d/Fuselage/UpperWhite",
        500.0,
        -68.0,
        200.0,
        Vec3::NEG_X,
    );
    let lower = query(
        &n43,
        "/Wp3d/Fuselage/LowerGrey",
        500.0,
        -68.0,
        108.0,
        Vec3::NEG_X,
    );
    let cheat = query(
        &n43,
        "/Wp3d/Fuselage/UpperWhite",
        500.0,
        -68.0,
        143.7,
        Vec3::NEG_X,
    );
    assert!(upper.albedo.min_element() > 0.72 && upper.albedo.max_element() < 0.94);
    assert!(lower.albedo.y > 0.36 && lower.albedo.y < 0.56);
    assert!(
        cheat.albedo.z > 0.40 && cheat.albedo.x < 0.15,
        "cerulean cheatline: {cheat:?}"
    );

    // Two-tone LF belly radome on actual prim paths `/Wp3d/Radome/LfBellyForwardCap` & `LfBellyAftShell`.
    let lf_fwd = query(
        &n43,
        "/Wp3d/Radome/LfBellyForwardCap",
        350.0,
        0.0,
        48.0,
        Vec3::NEG_Z,
    );
    let lf_aft = query(
        &n43,
        "/Wp3d/Radome/LfBellyAftShell",
        465.0,
        0.0,
        48.0,
        Vec3::NEG_Z,
    );
    assert!(
        lf_fwd.metallic > 0.25 && lf_fwd.albedo.y > 0.20,
        "LF fwd silver cap: {lf_fwd:?}"
    );
    assert!(
        lf_aft.albedo.max_element() < 0.04,
        "LF aft gloss black: {lf_aft:?}"
    );
}

#[test]
fn fuselage_title_reads_left_to_right_on_built_mesh() {
    let prims = wp3d_mesh_prims();
    let n43 = Wp3dSkin::for_livery(&prims, Wp3dLivery::N43rf).unwrap_or_else(|e| panic!("{e}"));
    // Centred at FS 654.5, WL 189 on the cylindrical shoulder (`R=68"` @ WL 150).
    let title_profile = |side: f32| -> Vec<bool> {
        (-190..=190)
            .map(|i| {
                let fs = 654.5 - side * (i as f32);
                (-8..=8).any(|dz| {
                    let wl = 189.0 + dz as f32;
                    let bl = (68.0_f32 * 68.0 - (wl - 150.0).powi(2)).max(1.0).sqrt();
                    let n = Vec3::new(side * bl, 0.0, wl - 150.0).normalize();
                    let s = query(&n43, "/Wp3d/Fuselage/UpperWhite", fs, side * bl, wl, n);
                    s.albedo.max_element() < 0.12
                })
            })
            .collect()
    };
    let port_row = title_profile(-1.0);
    let stbd_row = title_profile(1.0);
    let matches = port_row
        .iter()
        .zip(&stbd_row)
        .filter(|(a, b)| a == b)
        .count();
    assert!(
        matches > port_row.len() - 6,
        "title mirrored on starboard ({matches}/{})",
        port_row.len()
    );
}

#[test]
fn us_flags_noaa_emblem_and_distinct_tail_registrations_hold_on_built_mesh() {
    let prims = wp3d_mesh_prims();
    let n43 = Wp3dSkin::for_livery(&prims, Wp3dLivery::N43rf).unwrap_or_else(|e| panic!("{e}"));
    let n42 = Wp3dSkin::for_livery(&prims, Wp3dLivery::N42rf).unwrap_or_else(|e| panic!("{e}"));

    // Union-forward US flags on forward fuselage (FS 366 WL 189.5) & vertical fin (FS 1182 WL 311).
    for (part, fs_c, wl_c, is_hull) in [
        ("/Wp3d/Fuselage/UpperWhite", 366.0_f32, 189.5_f32, true),
        ("/Wp3d/Empennage/VerticalTail", 1182.0, 311.0, false),
    ] {
        for side in [-1.0_f32, 1.0] {
            let mut navy = 0_u32;
            for ix in -2..=2 {
                for iz in -2..=2 {
                    let wl = wl_c + 4.6 + iz as f32 * 0.35;
                    let (bl, n) = if is_hull {
                        let b = (68.0_f32 * 68.0 - (wl - 150.0).powi(2)).max(1.0).sqrt();
                        (side * b, Vec3::new(side * b, 0.0, wl - 150.0).normalize())
                    } else {
                        (side * 8.0, Vec3::new(side, 0.0, 0.0))
                    };
                    let s = query(&n43, part, fs_c - 12.0 + ix as f32 * 0.4, bl, wl, n);
                    if s.albedo.z > s.albedo.x * 2.0 && s.albedo.z < 0.22 {
                        navy = navy.wrapping_add(1);
                    }
                }
            }
            assert!(
                navy >= 6,
                "US flag blue union not forward on {part} side={side} (navy={navy})"
            );
        }
    }

    // N43RF vs N42RF differ on fin registration (`3` vs `2`) at FS 1173 WL 239.5 and clear rudder hinge.
    let mut fin_diffs = 0_usize;
    for dx in -6..=6 {
        for dz in -5..=5 {
            let a = query(
                &n43,
                "/Wp3d/Empennage/VerticalTail",
                1173.0 + dx as f32,
                -8.0,
                239.5 + dz as f32,
                Vec3::NEG_X,
            );
            let b = query(
                &n42,
                "/Wp3d/Empennage/VerticalTail",
                1173.0 + dx as f32,
                -8.0,
                239.5 + dz as f32,
                Vec3::NEG_X,
            );
            if (a.albedo - b.albedo).length() > 0.25 {
                fin_diffs = fin_diffs.wrapping_add(1);
            }
        }
    }
    assert!(
        fin_diffs > 8,
        "N43RF vs N42RF fin tail reg must differ ({fin_diffs})"
    );
    let hinge_clean = query(
        &n43,
        "/Wp3d/Empennage/VerticalTail",
        RUDDER_HINGE_FS_IN,
        -8.0,
        239.5,
        Vec3::NEG_X,
    );
    assert!(
        hinge_clean.albedo.min_element() > 0.65,
        "fin reg overlaps rudder hinge"
    );
}

#[test]
fn four_allison_t56_exhaust_soot_plumes_and_barber_probes_verify_on_built_mesh() {
    let prims = wp3d_mesh_prims();
    let n43 = Wp3dSkin::for_livery(&prims, Wp3dLivery::N43rf).unwrap_or_else(|e| panic!("{e}"));

    // Every one of the 4 overwing T56-A-14 engines leaves a darker, rougher soot plume aft of its nacelle.
    for spec in &NACELLE_SPECS {
        let clean = query(
            &n43,
            "/Wp3d/Wing/UpperSkin",
            585.0,
            spec.bl_in + spec.bl_in.signum() * 60.0,
            spec.exhaust_wl_in,
            Vec3::Z,
        );
        let soot = query(
            &n43,
            "/Wp3d/Wing/UpperSkin",
            spec.exhaust_exit_fs_in + 30.0,
            spec.bl_in,
            spec.exhaust_wl_in,
            Vec3::Z,
        );
        assert!(
            soot.albedo.length() < clean.albedo.length() * 0.78,
            "engine #{} missing overwing soot darkening: soot={soot:?} vs clean={clean:?}",
            spec.engine_index + 1
        );
        assert!(
            soot.roughness > clean.roughness + 0.10,
            "engine #{} missing soot roughness increase: soot={} vs clean={}",
            spec.engine_index + 1,
            soot.roughness,
            clean.roughness
        );
    }

    // Barber-pole probes alternate red and white bands on actual prim paths.
    let nose_has_red = (30..135).any(|fs| {
        let s = query(
            &n43,
            "/Wp3d/Probes/NoseGustProbeBoomRed",
            fs as f32,
            22.0,
            154.0,
            Vec3::Z,
        );
        s.albedo.x > 0.35 && s.albedo.z < 0.08
    });
    let wing_has_red = (476..540).any(|fs| {
        let s = query(
            &n43,
            "/Wp3d/Probes/PortWingtipGustProbeBoomRed",
            fs as f32,
            -596.0,
            148.0,
            Vec3::Z,
        );
        s.albedo.x > 0.35 && s.albedo.z < 0.08
    });
    assert!(
        nose_has_red && wing_has_red,
        "barber-pole gust probes missing insignia red bands"
    );
}
