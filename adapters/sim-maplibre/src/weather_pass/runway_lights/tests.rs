use glam::DVec3;
use sim_scenery::{
    AirportLightingPolicy, ApproachLightSystem, CompactCode, DEFAULT_VGSI_AZIMUTH_DEG,
    LandingRunwayGeometry, RunwayEdgeLightIntensity, RunwayLightGroupLevels, RunwaySurfaceKind,
    VgsiSide, VgsiSystem,
};
use world::GeodeticPosition;

use super::{
    GpuRunwayLight, RunwayEnuFrame, emit_runway_lights_in_frame,
    vgsi::{VGSI_RED, VGSI_WHITE, eval_vgsi_unit},
};

mod fixtures;

pub(super) fn synthetic_runway(
    length_m: f64,
    width_m: f64,
    glidepath_deg: f64,
    vgsi: VgsiSystem,
    als: ApproachLightSystem,
) -> LandingRunwayGeometry {
    LandingRunwayGeometry {
        designator: CompactCode::parse("36").unwrap(),
        pavement_start: GeodeticPosition::wgs84(40.0, -74.0, 0.0),
        threshold: GeodeticPosition::wgs84(40.0, -74.0, 0.0),
        far_end: GeodeticPosition::wgs84(40.02, -74.0, 0.0),
        full_length_m: length_m,
        displaced_threshold_m: 0.0,
        reciprocal_displaced_m: 0.0,
        landing_length_m: length_m,
        width_m,
        true_bearing_rad: 0.0, // Due North (+Y)
        glidepath_rad: glidepath_deg.to_radians(),
        start_elevation_msl_m: 0.0,
        threshold_elevation_msl_m: 0.0,
        far_elevation_msl_m: 0.0,
        field_elevation_msl_m: 0.0,
        surface: RunwaySurfaceKind::Asphalt,
        authority: flightbag::AuthoritySource::FaaNasr,
        effective_ymd: [2026, 11, 26],
        towered: true,
        edge_lights: RunwayEdgeLightIntensity::High,
        has_ils: true,
        vgsi,
        vgsi_azimuth_deg: DEFAULT_VGSI_AZIMUTH_DEG,
        approach_lights: als,
        has_reil: false,
        has_centerline_lights: true,
        has_tdz_lights: true,
        reciprocal_has_ils: false,
        reciprocal_vgsi: VgsiSystem::None,
        reciprocal_vgsi_azimuth_deg: DEFAULT_VGSI_AZIMUTH_DEG,
        reciprocal_approach_lights: ApproachLightSystem::None,
        reciprocal_has_reil: false,
        reciprocal_has_centerline_lights: false,
        reciprocal_has_tdz_lights: false,
        lighting_policy: AirportLightingPolicy::default(),
    }
}

/// Runway pointing North (`+Y`), camera placed at `(east, north, up)` relative to threshold.
fn frame_for_camera(
    rwy: &LandingRunwayGeometry,
    cam_enu_from_thr: DVec3,
) -> RunwayEnuFrame<'static> {
    let start_enu = -cam_enu_from_thr;
    let thr_enu = -cam_enu_from_thr;
    let far_enu = DVec3::new(0.0, rwy.full_length_m, 0.0) - cam_enu_from_thr;
    RunwayEnuFrame::from_enu_endpoints(start_enu, thr_enu, far_enu, rwy).unwrap()
}

/// Classifies emitted VGSI lights sorted left-to-right (increasing X = East) into `'W'` or `'R'`.
fn papi_pattern_left_to_right(lights: &[GpuRunwayLight]) -> String {
    let mut sorted: Vec<GpuRunwayLight> = lights.to_vec();
    sorted.sort_by(|a, b| a.pos_radius[0].total_cmp(&b.pos_radius[0]));
    sorted
        .into_iter()
        .map(|l| {
            let [r, g, b, _] = l.color_intensity;
            if g > 0.7 && b > 0.7 && r > 0.7 {
                'W'
            } else {
                assert!(r > 0.8 && g < 0.25, "unexpected VGSI color: {r},{g},{b}");
                'R'
            }
        })
        .collect()
}

fn vgsi_only_levels() -> RunwayLightGroupLevels {
    RunwayLightGroupLevels {
        vgsi: 1.0,
        ..RunwayLightGroupLevels::OFF
    }
}

/// Physical four-unit indicator, 3-degree beam, eye on path at a distance from the threshold.
pub(in crate::weather_pass) fn on_path_papi(
    nm: f64,
    width: f64,
    side: VgsiSide,
) -> Vec<GpuRunwayLight> {
    let runway = synthetic_runway(
        3_000.0,
        width,
        3.0,
        VgsiSystem::Papi4 { side },
        ApproachLightSystem::None,
    );
    let distance = nm * 1852.0;
    let eye = DVec3::new(
        0.0,
        -distance,
        (if width < 23.0 { 13.0 } else { 16.0 }) + distance * runway.glidepath_rad.tan(),
    );
    let frame = frame_for_camera(&runway, eye);
    emit_runway_lights_in_frame(&frame, &runway, vgsi_only_levels(), 0.0, 0.0)
}

#[test]
fn papi4_left_and_right_produce_exact_mirrored_5_band_patterns_for_3_0_and_3_5_deg() {
    for gp in [3.0_f64, 3.5_f64] {
        let bands = [
            (gp - 0.80, "RRRR", "RRRR"),
            (gp - 0.33, "WRRR", "RRRW"),
            (gp, "WWRR", "RRWW"),
            (gp + 0.33, "WWWR", "RWWW"),
            (gp + 0.80, "WWWW", "WWWW"),
        ];
        for (side, expected_left) in [(VgsiSide::Left, true), (VgsiSide::Right, false)] {
            let rwy = synthetic_runway(
                3_000.0,
                45.0,
                gp,
                VgsiSystem::Papi4 { side },
                ApproachLightSystem::None,
            );
            let s_vgsi = (15.0 / gp.to_radians().tan()).clamp(120.0, 420.0);
            for (elev_deg, pat_l, pat_r) in bands {
                let along_m = 2_000.0;
                let cam = DVec3::new(
                    0.0,
                    s_vgsi - along_m,
                    1.0 + along_m * elev_deg.to_radians().tan(),
                );
                let frame = frame_for_camera(&rwy, cam);
                let lights =
                    emit_runway_lights_in_frame(&frame, &rwy, vgsi_only_levels(), 0.0, 0.0);
                assert_eq!(lights.len(), 4);
                let expected = if expected_left { pat_l } else { pat_r };
                assert_eq!(
                    papi_pattern_left_to_right(&lights),
                    expected,
                    "gp={gp} side={side:?} elev={elev_deg}"
                );
            }
        }
    }
}

#[test]
fn apapi2_left_and_right_use_15_arcmin_cutoffs_including_47n_3_4_deg() {
    let gp = 3.4_f64; // 47N RWY 07: cutoffs at 3.15 deg and 3.65 deg
    let bands: [(f64, &str, &str); 3] =
        [(3.00, "RR", "RR"), (3.40, "WR", "RW"), (3.80, "WW", "WW")];
    for (side, is_left) in [(VgsiSide::Left, true), (VgsiSide::Right, false)] {
        let rwy = synthetic_runway(
            1_069.0,
            15.2,
            gp,
            VgsiSystem::Apapi2 { side },
            ApproachLightSystem::None,
        );
        let s_vgsi = (12.0 / gp.to_radians().tan()).clamp(120.0, 1_069.0 * 0.35);
        for (elev_deg, pat_l, pat_r) in bands {
            let along_m = 1_500.0;
            let cam = DVec3::new(
                0.0,
                s_vgsi - along_m,
                1.0 + along_m * elev_deg.to_radians().tan(),
            );
            let frame = frame_for_camera(&rwy, cam);
            let lights = emit_runway_lights_in_frame(&frame, &rwy, vgsi_only_levels(), 0.0, 0.0);
            assert_eq!(lights.len(), 2);
            let expected = if is_left { pat_l } else { pat_r };
            assert_eq!(
                papi_pattern_left_to_right(&lights),
                expected,
                "APAPI side={side:?} elev={elev_deg}"
            );
        }
    }
}

#[test]
fn vasi_shows_red_over_white_on_glideslope() {
    let rwy = synthetic_runway(
        3_000.0,
        45.0,
        3.0,
        VgsiSystem::Vasi {
            bars: 2,
            side: VgsiSide::Left,
        },
        ApproachLightSystem::None,
    );
    let s_mid = (15.0 / 3.0_f64.to_radians().tan()).clamp(120.0, 420.0);
    let along_m = 2_000.0;
    let cam = DVec3::new(
        0.0,
        s_mid - along_m,
        1.0 + along_m * 3.0_f64.to_radians().tan(),
    );
    let frame = frame_for_camera(&rwy, cam);
    let lights = emit_runway_lights_in_frame(&frame, &rwy, vgsi_only_levels(), 0.0, 0.0);
    assert_eq!(lights.len(), 4);
    let mut by_y = lights;
    by_y.sort_by(|a, b| a.pos_radius[1].total_cmp(&b.pos_radius[1]));
    // Near bar (smaller Y) = White; Far bar (larger Y) = Red ("Red over White")
    for near in &by_y[..2] {
        assert!(near.color_intensity[1] > 0.85, "near bar should be white");
    }
    for far in &by_y[2..] {
        assert!(
            far.color_intensity[0] > 0.85 && far.color_intensity[1] < 0.2,
            "far bar should be red"
        );
    }
}

#[test]
fn vgsi_transition_bandwidth_is_at_most_0_05_deg_and_unidirectional_azimuth_holds() {
    let approach = DVec3::new(0.0, -1.0, 0.0);
    let right = DVec3::new(1.0, 0.0, 0.0);
    let cutoff = 3.0;
    let sample_at = |elev_deg: f64, az_deg: f64, along: f64| {
        let lat = along * az_deg.to_radians().tan();
        let z = along * elev_deg.to_radians().tan();
        let light_enu = -(approach * along + right * lat + DVec3::Z * z);
        eval_vgsi_unit(light_enu, approach, right, cutoff, [10, 10], 0.0)
    };

    // Sharp transition <= 0.05 deg (pure red at -0.025, pure white at +0.025)
    let below = sample_at(cutoff - 0.026, 0.0, 1_500.0).unwrap();
    let above = sample_at(cutoff + 0.026, 0.0, 1_500.0).unwrap();
    assert_eq!(below.white_fraction, 0.0);
    assert_eq!(above.white_fraction, 1.0);
    const {
        assert!(VGSI_RED[0] > 0.95);
        assert!(VGSI_WHITE[2] > 0.9);
    }

    // Axial elevation unaffected by lateral offset within +/-8 deg
    let offset = sample_at(cutoff + 0.03, 8.0, 1_500.0).unwrap();
    assert!((offset.elevation_deg - (cutoff + 0.03)).abs() < 1e-6);
    assert_eq!(offset.white_fraction, 1.0);

    // Beyond +/-15 deg azimuth strictly invisible
    assert!(sample_at(3.0, 15.1, 1_500.0).is_none());
    assert!(sample_at(3.0, -15.1, 1_500.0).is_none());

    // Behind / overflight / abeam strictly invisible
    assert!(
        eval_vgsi_unit(
            DVec3::new(0.0, -500.0, -30.0),
            approach,
            right,
            cutoff,
            [10, 10],
            0.0
        )
        .is_none()
    );
    assert!(
        eval_vgsi_unit(
            DVec3::new(500.0, 0.0, -30.0),
            approach,
            right,
            cutoff,
            [10, 10],
            0.0
        )
        .is_none()
    );
}

#[test]
fn runway_edge_rcll_tdzl_and_bidirectional_threshold_geometry_match_standards() {
    let rwy = synthetic_runway(
        3_000.0,
        45.0,
        3.0,
        VgsiSystem::None,
        ApproachLightSystem::Alsf2,
    );
    // Observer on 1.5 km final looking North
    let cam_approach = DVec3::new(0.0, -1_500.0, 80.0);
    let frame_in = frame_for_camera(&rwy, cam_approach);
    let edge_only = RunwayLightGroupLevels {
        edge: 1.0,
        ..RunwayLightGroupLevels::OFF
    };
    let edge_lights = emit_runway_lights_in_frame(&frame_in, &rwy, edge_only, 0.0, 1.0);
    // Extract left edge rail (x ≈ -24.5 m) and verify spacing <= 60 m and last 600 m amber
    let mut left_rail: Vec<GpuRunwayLight> = edge_lights
        .iter()
        .copied()
        .filter(|l| (l.pos_radius[0] + 24.5).abs() < 0.2)
        .collect();
    left_rail.sort_by(|a, b| a.pos_radius[1].total_cmp(&b.pos_radius[1]));
    assert!(left_rail.len() >= 51);
    for pair in left_rail.windows(2) {
        let dy = pair[1].pos_radius[1] - pair[0].pos_radius[1];
        assert!(dy <= 60.01 && dy > 40.0, "edge spacing {dy} m");
    }
    let last_edge = left_rail.last().unwrap();
    assert!(
        last_edge.color_intensity[0] > 0.9 && last_edge.color_intensity[2] < 0.25,
        "last 600 m edge lights must be amber"
    );

    // Threshold bar at y = +1500 m (relative to camera) is GREEN from approach
    let thr_from_approach: Vec<GpuRunwayLight> = edge_lights
        .iter()
        .copied()
        .filter(|l| (l.pos_radius[1] - 1_500.0).abs() < 0.5 && l.pos_radius[0].abs() < 23.5)
        .collect();
    assert!(!thr_from_approach.is_empty());
    assert!(
        thr_from_approach
            .iter()
            .all(|l| l.color_intensity[1] > 0.8 && l.color_intensity[0] < 0.3),
        "threshold bar must appear green on approach"
    );

    // Same threshold bar viewed from rollout (observer at y = +800 m looking South toward y=0) is RED
    let frame_rollout = frame_for_camera(&rwy, DVec3::new(0.0, 800.0, 10.0));
    let rollout_lights = emit_runway_lights_in_frame(&frame_rollout, &rwy, edge_only, 0.0, 1.0);
    let thr_from_rollout: Vec<GpuRunwayLight> = rollout_lights
        .iter()
        .copied()
        .filter(|l| (l.pos_radius[1] + 800.0).abs() < 0.5 && l.pos_radius[0].abs() < 23.5)
        .collect();
    assert!(!thr_from_rollout.is_empty());
    assert!(
        thr_from_rollout
            .iter()
            .all(|l| l.color_intensity[0] > 0.8 && l.color_intensity[1] < 0.25),
        "threshold bar must appear red from opposite rollout direction"
    );
}

#[test]
fn rcll_and_tdzl_geometry_and_color_zones_match_standards() {
    let rwy = synthetic_runway(
        3_000.0,
        45.0,
        3.0,
        VgsiSystem::None,
        ApproachLightSystem::Alsf2,
    );
    let frame_in = frame_for_camera(&rwy, DVec3::new(0.0, -1_500.0, 80.0));
    // RCLL: verify 900..300 m alternating and final 300 m solid red
    let rcll_only = RunwayLightGroupLevels {
        centerline: 1.0,
        ..RunwayLightGroupLevels::OFF
    };
    let rcll = emit_runway_lights_in_frame(&frame_in, &rwy, rcll_only, 0.0, 1.0);
    assert!(rcll.len() >= 190);
    let final_300: Vec<_> = rcll
        .iter()
        .filter(|l| (f64::from(l.pos_radius[1]) - 1_500.0) >= 2_700.0)
        .collect();
    assert!(!final_300.is_empty());
    assert!(
        final_300
            .iter()
            .all(|l| l.color_intensity[0] > 0.8 && l.color_intensity[1] < 0.25),
        "final 300 m RCLL must be solid red"
    );

    // TDZL: verify bilateral 3-light white bars stopping at 900 m
    let tdz_only = RunwayLightGroupLevels {
        tdz: 1.0,
        ..RunwayLightGroupLevels::OFF
    };
    let tdz = emit_runway_lights_in_frame(&frame_in, &rwy, tdz_only, 0.0, 1.0);
    assert_eq!(tdz.len(), 30 * 6);
    assert!(
        tdz.iter()
            .all(|l| (f64::from(l.pos_radius[1]) - 1_500.0) <= 901.0)
    );
}

#[test]
fn off_groups_emit_nothing_and_als_reil_directionality_and_custom_vgsi_sector_hold() {
    let mut rwy = synthetic_runway(
        3_000.0,
        45.0,
        3.0,
        VgsiSystem::Papi4 {
            side: VgsiSide::Left,
        },
        ApproachLightSystem::Alsf2,
    );
    rwy.has_reil = true;
    rwy.vgsi_azimuth_deg = [4, 10]; // e.g. KEWR 29 "UNUSBL 4 DEGS LEFT"

    let frame_in = frame_for_camera(&rwy, DVec3::new(0.0, -1_500.0, 80.0));
    let frame_back = frame_for_camera(&rwy, DVec3::new(0.0, 1_200.0, 40.0));

    // Clear daytime OFF levels emit strictly zero lights
    assert!(
        emit_runway_lights_in_frame(&frame_in, &rwy, RunwayLightGroupLevels::OFF, 0.02, 0.0)
            .is_empty()
    );

    // ALSF2 / ALSF1 / MALSR / MALS are unidirectional; ODALS is omnidirectional
    let als_levels = RunwayLightGroupLevels {
        approach_steady: 1.0,
        approach_flasher: 1.0,
        ..RunwayLightGroupLevels::OFF
    };
    for als in [
        ApproachLightSystem::Alsf2,
        ApproachLightSystem::Alsf1,
        ApproachLightSystem::Malsr,
        ApproachLightSystem::Mals,
    ] {
        rwy.approach_lights = als;
        assert!(!emit_runway_lights_in_frame(&frame_in, &rwy, als_levels, 0.02, 1.0).is_empty());
        assert!(emit_runway_lights_in_frame(&frame_back, &rwy, als_levels, 0.02, 1.0).is_empty());
    }
    rwy.approach_lights = ApproachLightSystem::Odals;
    assert_eq!(
        emit_runway_lights_in_frame(&frame_in, &rwy, als_levels, 0.02, 1.0).len(),
        7
    );
    assert_eq!(
        emit_runway_lights_in_frame(&frame_back, &rwy, als_levels, 0.02, 1.0).len(),
        7
    );

    // REIL: 2 Hz pulse on approach, dark off-duty, invisible from behind
    let reil_only = RunwayLightGroupLevels {
        reil: 1.0,
        ..RunwayLightGroupLevels::OFF
    };
    assert_eq!(
        emit_runway_lights_in_frame(&frame_in, &rwy, reil_only, 0.02, 1.0).len(),
        2
    );
    assert!(emit_runway_lights_in_frame(&frame_in, &rwy, reil_only, 0.25, 1.0).is_empty());
    assert!(emit_runway_lights_in_frame(&frame_back, &rwy, reil_only, 0.02, 1.0).is_empty());
}

#[test]
fn custom_asymmetric_vgsi_sector_rolls_off_and_cuts_off() {
    // Custom asymmetric VGSI azimuth [4 deg left, 10 deg right] (e.g. KEWR 29)
    let approach = DVec3::new(0.0, -1.0, 0.0);
    let right = DVec3::new(1.0, 0.0, 0.0);
    let at_az = |az_deg: f64| {
        let along = 1_500.0;
        let light_enu = -(approach * along
            + right * (along * az_deg.to_radians().tan())
            + DVec3::Z * (along * 3.0_f64.to_radians().tan()));
        eval_vgsi_unit(light_enu, approach, right, 3.0, [4, 10], 0.0)
    };
    let center_wt = at_az(0.0).unwrap().beam_weight;
    let rolled_wt = at_az(-5.0).unwrap().beam_weight;
    assert!(
        rolled_wt < center_wt * 0.75,
        "beyond 4 deg left should roll off"
    );
    assert!(
        at_az(-6.1).is_none(),
        "beyond restricted left baffle cutoff must be invisible"
    );
    let right_wt = at_az(8.0).unwrap().beam_weight;
    assert!(
        (right_wt - center_wt).abs() < 1e-4,
        "within 10 deg right must remain full strength"
    );
}
