//! Unit verification for [`Wp3dSkin`]: classic NOAA scheme, edged sky-blue cheatline,
//! two-tone LF belly radome, barber-pole probes, non-mirrored `"UNITED STATES
//! DEPT. OF COMMERCE"` titles, union-forward US flags, NOAA meatball emblem,
//! `N43RF`/`N42RF` fin registrations, mission tally & character art, Lockheed
//! panel seams/rivet dimples, and 4x Allison T56 exhaust soot plumes.

use glam::Vec3;

use super::{MarkingKind, SkinPaint, SkinQuery, Wp3dLivery, Wp3dSkin};
use crate::drawing::{RUDDER_HINGE_FS_IN, station_to_m};
use crate::stations::NACELLE_SPECS;

fn sample_at(skin: &Wp3dSkin, part: &str, fs: f32, bl: f32, wl: f32, normal: Vec3) -> SkinPaint {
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
fn classic_noaa_white_gull_grey_and_edged_cheatline_match_photos() {
    let skin = Wp3dSkin::new(&[]).expect("default N43RF skin");
    let part = "/Wp3d/Fuselage/Shell";
    // Upper fuselage gloss white stays below clipping (~0.75..0.90 linear).
    let upper = sample_at(&skin, part, 500.0, -68.0, 200.0, Vec3::NEG_X);
    assert!(upper.albedo.min_element() > 0.72, "upper white: {upper:?}");
    assert!(upper.albedo.max_element() < 0.94, "never clips: {upper:?}");
    assert!(upper.roughness > 0.20 && upper.roughness < 0.36);

    // Lower fuselage belly Light Gull Grey.
    let lower = sample_at(&skin, part, 500.0, -68.0, 108.0, Vec3::NEG_X);
    assert!(
        lower.albedo.y > 0.36 && lower.albedo.y < 0.56,
        "gull grey: {lower:?}"
    );

    // Symmetric stripe about WL 143.7: sky blue core, white gaps, and a navy pinstripe on
    // each edge (`ext_09` close-up).
    let c = super::scheme::cheatline_center_wl(500.0);
    let upper_navy = sample_at(&skin, part, 500.0, -68.0, c + 4.95, Vec3::NEG_X);
    let main_sky = sample_at(&skin, part, 500.0, -68.0, c, Vec3::NEG_X);
    let lower_navy = sample_at(&skin, part, 500.0, -68.0, c - 4.95, Vec3::NEG_X);
    assert!(upper_navy.albedo.z > upper_navy.albedo.x * 4.0 && upper_navy.albedo.z < 0.20);
    assert!(
        main_sky.albedo.z > 0.40 && main_sky.albedo.x < 0.14,
        "cerulean: {main_sky:?}"
    );
    assert!(lower_navy.albedo.z > lower_navy.albedo.x * 4.0 && lower_navy.albedo.z < 0.20);

    // The stripe stays level to FS 1000, then rises gently to the tail cone joint.
    let rise = super::scheme::cheatline_center_wl(1236.0) - c;
    assert!((5.0..10.0).contains(&rise), "aft rise {rise} in");
    let mut prev_wl = super::scheme::cheatline_center_wl(860.0);
    for fs in (880..=1160).step_by(20) {
        let wl = super::scheme::cheatline_center_wl(fs as f32);
        assert!(
            wl >= prev_wl,
            "aft cheatline must upsweep monotonically at FS {fs}"
        );
        prev_wl = wl;
    }
    let fin_base = sample_at(
        &skin,
        "/Wp3d/Empennage/VerticalTail",
        1165.0,
        -6.0,
        210.0,
        Vec3::NEG_X,
    );
    assert!(
        fin_base.albedo.min_element() > 0.70,
        "zero cyan bleed on vertical fin: {fin_base:?}"
    );
    let aft_sky = sample_at(
        &skin,
        part,
        1120.0,
        -44.0,
        super::scheme::cheatline_center_wl(1120.0),
        Vec3::NEG_X,
    );
    assert!(
        aft_sky.albedo.z > 0.38 && aft_sky.albedo.x < 0.16,
        "aft upsweep: {aft_sky:?}"
    );
}

#[test]
fn nose_radome_antiglare_lf_belly_radome_and_barber_probes_match_photos() {
    let skin = Wp3dSkin::new(&[]).expect("skin");
    // Gloss black nose weather radome.
    let nose = sample_at(&skin, "/Wp3d/Fuselage/Shell", 132.0, 0.0, 132.0, Vec3::Y);
    assert!(
        nose.albedo.max_element() < 0.04 && nose.roughness < 0.22,
        "nose: {nose:?}"
    );
    // Matte black anti-glare strip ahead of cockpit windshield.
    let glare = sample_at(&skin, "/Wp3d/Fuselage/Shell", 174.0, 0.0, 174.0, Vec3::Z);
    assert!(
        glare.albedo.max_element() < 0.04 && glare.roughness > 0.65,
        "glare: {glare:?}"
    );

    // Two-tone LF belly radar radome: fwd satin silver-grey vs aft gloss black.
    let lf_fwd = sample_at(&skin, "/Wp3d/Radome/LfBelly", 350.0, 0.0, 48.0, Vec3::NEG_Z);
    let lf_aft = sample_at(&skin, "/Wp3d/Radome/LfBelly", 465.0, 0.0, 48.0, Vec3::NEG_Z);
    assert!(
        lf_fwd.metallic > 0.25 && lf_fwd.albedo.y > 0.22,
        "LF silver: {lf_fwd:?}"
    );
    assert!(
        lf_aft.albedo.max_element() < 0.04 && lf_aft.roughness < 0.22,
        "LF black: {lf_aft:?}"
    );

    // Starboard nose gust probe & port wingtip probe alternate crisp red and white bands.
    let probe_red_seen = (30..135).any(|fs| {
        let s = sample_at(
            &skin,
            "/Wp3d/Probes/NoseGust",
            fs as f32,
            22.0,
            154.0,
            Vec3::Z,
        );
        s.albedo.x > 0.38 && s.albedo.z < 0.08
    });
    let probe_white_seen = (30..135).any(|fs| {
        let s = sample_at(
            &skin,
            "/Wp3d/Probes/NoseGust",
            fs as f32,
            22.0,
            154.0,
            Vec3::Z,
        );
        s.albedo.min_element() > 0.65
    });
    assert!(
        probe_red_seen && probe_white_seen,
        "nose barber-pole stripes"
    );

    let tip_red = (476..540).any(|fs| {
        let s = sample_at(
            &skin,
            "/Wp3d/Probes/PortWingtip",
            fs as f32,
            -596.0,
            148.0,
            Vec3::Z,
        );
        s.albedo.x > 0.38 && s.albedo.z < 0.08
    });
    assert!(tip_red, "port wingtip barber-pole red stripe");
}

#[test]
fn fuselage_title_reads_left_to_right_on_both_sides_never_mirrored() {
    let skin = Wp3dSkin::new(&[]).expect("skin");
    // Sample horizontal ink profile along title height on both sides.
    let sample_row = |side: f32| -> Vec<bool> {
        (-195..=195)
            .map(|i| {
                // Step left-to-right in each side's reading frame:
                // port (-1): increasing FS; starboard (+1): decreasing FS.
                let fs = 654.5 - side * (i as f32);
                (-7..=7).any(|dz| {
                    let s = sample_at(
                        &skin,
                        "/Wp3d/Fuselage/Shell",
                        fs,
                        side * 68.0,
                        189.0 + dz as f32,
                        Vec3::new(side, 0.0, 0.0),
                    );
                    s.albedo.max_element() < 0.12
                })
            })
            .collect()
    };
    let port = sample_row(-1.0);
    let stbd = sample_row(1.0);
    let port_ink = port.iter().filter(|&&b| b).count();
    assert!(port_ink > 120, "title rendered on port ({port_ink})");
    // In each side's own left-to-right reading frame, port and starboard MUST match!
    let matching = port.iter().zip(stbd.iter()).filter(|(a, b)| a == b).count();
    assert!(
        matching > port.len() - 6,
        "starboard title must read L-to-R identically to port: {matching}/{}",
        port.len()
    );
    // And in raw FS order (without reversing), asymmetric text must NOT match its mirror.
    let mirror_match = port
        .iter()
        .zip(stbd.iter().rev())
        .filter(|(a, b)| a == b)
        .count();
    assert!(
        mirror_match < port.len() - 30,
        "title must not be mirrored on starboard"
    );
}

#[test]
fn us_flags_always_place_blue_union_canton_forward_on_both_sides() {
    let skin = Wp3dSkin::new(&[]).expect("skin");
    for (part, fs_c, wl_c, bl_abs, half_w, half_h) in [
        (
            "/Wp3d/Fuselage/Shell",
            366.0_f32,
            189.5_f32,
            68.0_f32,
            20.0_f32,
            10.5_f32,
        ),
        (
            "/Wp3d/Empennage/VerticalFin",
            1182.0,
            311.0,
            8.0,
            19.5,
            10.25,
        ),
    ] {
        for side in [-1.0_f32, 1.0] {
            // Average over a small patch inside the forward upper corner (smaller FS = nose-ward)
            // so individual white stars do not skew the deep-navy canton check.
            let mut fwd_blue = 0_u32;
            let mut fwd_star = 0_u32;
            for ix in -3..=3 {
                for iz in -3..=3 {
                    let s = sample_at(
                        &skin,
                        part,
                        fs_c - half_w * 0.60 + ix as f32 * 0.06 * half_w,
                        side * bl_abs,
                        wl_c + half_h * 0.45 + iz as f32 * 0.08 * half_h,
                        Vec3::new(side, 0.0, 0.0),
                    );
                    if s.albedo.z > s.albedo.x * 2.0 && s.albedo.z < 0.20 {
                        fwd_blue += 1;
                    } else if s.albedo.min_element() > 0.45 {
                        fwd_star += 1;
                    }
                }
            }
            // Aft upper corner (larger FS = tail-ward) MUST be red/white stripes (zero navy).
            let aft_top = sample_at(
                &skin,
                part,
                fs_c + half_w * 0.65,
                side * bl_abs,
                wl_c + half_h * 0.45,
                Vec3::new(side, 0.0, 0.0),
            );
            assert!(
                fwd_blue >= 20 && fwd_star >= 1,
                "union canton (navy + stars) must face forward on {part} side={side}: blue={fwd_blue}, stars={fwd_star}"
            );
            assert!(
                aft_top.albedo.x >= aft_top.albedo.z,
                "fly stripes must trail aft on {part} side={side}: {aft_top:?}"
            );
        }
    }
}

#[test]
fn noaa_meatball_and_tail_registrations_differ_between_n43rf_and_n42rf() {
    let n43 = Wp3dSkin::for_livery(&[], Wp3dLivery::N43rf).expect("N43RF");
    let n42 = Wp3dSkin::for_livery(&[], Wp3dLivery::N42rf).expect("N42RF");
    let fin = "/Wp3d/Empennage/VerticalFin";
    for side in [-1.0_f32, 1.0] {
        let n = Vec3::new(side, 0.0, 0.0);
        let top = sample_at(&n43, fin, 1182.0, side * 8.0, 291.0, n);
        let mid = sample_at(&n43, fin, 1182.0, side * 8.0, 271.9, n);
        let bot = sample_at(&n43, fin, 1182.0, side * 8.0, 261.0, n);
        assert!(top.albedo.z > top.albedo.x * 2.5 && top.albedo.z < 0.25);
        assert!(mid.albedo.min_element() > 0.60, "white gull: {mid:?}");
        assert!(bot.albedo.z > 0.35 && bot.albedo.x < 0.16);
        let hinge_dark = (-6..=6).any(|dz| {
            let s = sample_at(
                &n43,
                fin,
                RUDDER_HINGE_FS_IN,
                side * 8.0,
                239.5 + dz as f32,
                n,
            );
            s.albedo.max_element() < 0.20
        });
        assert!(!hinge_dark, "tail registration must clear rudder hinge");
    }
    let mut diffs = 0_usize;
    for dx in -6..=6 {
        for dz in -5..=5 {
            let a = sample_at(
                &n43,
                fin,
                1173.0 + dx as f32,
                -8.0,
                239.5 + dz as f32,
                Vec3::NEG_X,
            );
            let b = sample_at(
                &n42,
                fin,
                1173.0 + dx as f32,
                -8.0,
                239.5 + dz as f32,
                Vec3::NEG_X,
            );
            if (a.albedo - b.albedo).length() > 0.25 {
                diffs += 1;
            }
        }
    }
    assert!(diffs > 8, "N43RF and N42RF must differ ({diffs})");
    let piggy = sample_at(
        &n43,
        "/Wp3d/Fuselage/Shell",
        809.0,
        -68.0,
        161.0,
        Vec3::NEG_X,
    );
    let kermit = sample_at(
        &n42,
        "/Wp3d/Fuselage/Shell",
        809.0,
        -68.0,
        161.0,
        Vec3::NEG_X,
    );
    assert!(piggy.albedo.x > piggy.albedo.y && kermit.albedo.y > kermit.albedo.x);
}

#[test]
fn marking_sites_seams_walkways_and_exit_clearance_work() {
    let n43 = Wp3dSkin::for_livery(&[], Wp3dLivery::N43rf).expect("N43RF");
    let sites = n43.marking_sites();
    for kind in [
        MarkingKind::FuselageTitle,
        MarkingKind::NationalFlag,
        MarkingKind::NoaaEmblem,
        MarkingKind::TailRegistration,
        MarkingKind::CharacterArt,
        MarkingKind::MissionMarks,
    ] {
        assert!(sites.iter().any(|s| s.kind == kind), "missing {kind:?}");
    }
    let on_seam = sample_at(
        &n43,
        "/Wp3d/Fuselage/Shell",
        571.2,
        -68.0,
        150.0,
        Vec3::NEG_X,
    );
    let off_seam = sample_at(
        &n43,
        "/Wp3d/Fuselage/Shell",
        576.0,
        -68.0,
        150.0,
        Vec3::NEG_X,
    );
    assert!(on_seam.occlusion < off_seam.occlusion - 0.15, "seam AO");
    let wing_le = sample_at(&n43, "/Wp3d/Wing/Upper", 545.0, 254.0, 130.0, Vec3::Z);
    assert!(
        wing_le.metallic < 0.1 && (0.06..0.16).contains(&wing_le.albedo.y),
        "grey leading edge boot (`ext_09`): {wing_le:?}"
    );
    let walkway = sample_at(&n43, "/Wp3d/Wing/Upper", 615.0, 260.0, 132.0, Vec3::Z);
    assert!(walkway.roughness > 0.55 && walkway.albedo.max_element() < 0.36);
    let gap = sample_at(
        &n43,
        "/Wp3d/Fuselage/UpperWhite",
        538.0,
        -68.0,
        179.5,
        Vec3::NEG_X,
    );
    assert!(
        gap.albedo.min_element() > 0.72,
        "title clears exit: {gap:?}"
    );
}

#[test]
fn four_t56_exhaust_soot_plumes_and_livery_patina_work() {
    let n43 = Wp3dSkin::for_livery(&[], Wp3dLivery::N43rf).expect("N43RF");
    let n42 = Wp3dSkin::for_livery(&[], Wp3dLivery::N42rf).expect("N42RF");
    for spec in NACELLE_SPECS {
        let fs = spec.exhaust_exit_fs_in - 18.0;
        let soot = sample_at(
            &n43,
            "/Wp3d/Wing/Upper",
            fs,
            spec.bl_in,
            spec.exhaust_wl_in,
            Vec3::Z,
        );
        let clean = sample_at(
            &n43,
            "/Wp3d/Wing/Upper",
            fs,
            spec.bl_in + 62.0,
            spec.exhaust_wl_in,
            Vec3::Z,
        );
        assert!(
            soot.albedo.y < clean.albedo.y - 0.08 && soot.roughness > clean.roughness + 0.10,
            "engine #{} soot plume missing: soot={soot:?}, clean={clean:?}",
            spec.engine_index + 1
        );
    }
    let n43_soot = sample_at(&n43, "/Wp3d/Wing/Upper", 735.0, -187.0, 133.0, Vec3::Z);
    let n42_soot = sample_at(&n42, "/Wp3d/Wing/Upper", 735.0, -187.0, 133.0, Vec3::Z);
    assert!(n42_soot.albedo.y < n43_soot.albedo.y);
}

#[test]
fn flush_rivet_dimples_perturb_normals_and_paints_classifies_landed_prims() {
    let skin = Wp3dSkin::new(&[]).expect("skin");
    let left = sample_at(
        &skin,
        "/Wp3d/Fuselage/UpperWhite",
        571.55,
        -68.0,
        142.6,
        Vec3::NEG_X,
    );
    let right = sample_at(
        &skin,
        "/Wp3d/Fuselage/UpperWhite",
        571.75,
        -68.0,
        142.6,
        Vec3::NEG_X,
    );
    assert!(left.normal.y * right.normal.y < 0.0);
    for painted in [
        "/Wp3d/Fuselage/UpperWhite",
        "/Wp3d/Fuselage/LowerGrey",
        "/Wp3d/Fuselage/NoseAntiGlare",
        "/Wp3d/Wing/UpperSkin",
        "/Wp3d/Wing/FlapOutboardLeft",
        "/Wp3d/Empennage/VerticalTail",
        "/Wp3d/Empennage/HorizontalTail",
        "/Wp3d/Nacelles/Nacelle1",
        "/Wp3d/Radome/LfBellyForwardCap",
        "/Wp3d/Radome/LfBellyAftShell",
        "/Wp3d/Radome/TdrTailCone",
        "/Wp3d/Probes/NoseGustProbeBoomRed",
        "/Wp3d/Gear/Doors/NoseLeft",
    ] {
        assert!(Wp3dSkin::paints(painted), "expected painted: {painted}");
    }
    for excluded in [
        "/Wp3d/Glass/Windshield0",
        "/Wp3d/Wing/NavLightRed",
        "/Wp3d/Wing/WingtipStrobes",
        "/Wp3d/Probes/NoseGustProbeTip",
        "/Wp3d/Probes/NoseGustProbeStrut",
        "/Wp3d/Powerplant/ExhaustTailpipes",
        "/Wp3d/PropDisc2",
        "/Wp3d/FlightDeck/InstrumentPanel/Board",
        "/Wp3d/MissionCabin/Liner/QuiltedBlankets",
    ] {
        assert!(!Wp3dSkin::paints(excluded), "expected excluded: {excluded}");
    }
}

#[test]
fn the_entry_door_has_a_dark_gap_on_the_port_side_only() {
    let skin = Wp3dSkin::for_livery(&[], Wp3dLivery::N43rf).expect("N43RF");
    let part = "/Wp3d/Fuselage/UpperWhite";
    let port = sample_at(&skin, part, 829.0, -68.0, 176.0, Vec3::NEG_X);
    let starboard = sample_at(&skin, part, 829.0, 68.0, 176.0, Vec3::X);
    assert!(port.albedo.y < 0.4 * starboard.albedo.y, "{port:?}");
}
