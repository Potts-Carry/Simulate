//! Unit & integration tests for pure-Rust `flightdeck_core::ssi`.

use flightdeck_core::gdl90::{Gdl90ParticipantReport, encode_participant_frame};
use flightdeck_core::ssi::{
    SSI_DEFAULT_ANCHOR_CABIN_M, SSI_MAX_ZOOM_M_PER_M, SSI_MIN_ZOOM_M_PER_M, SSI_PHYSICAL_RADIUS_M,
    SsiOrientationMode,
};
use flightdeck_core::{
    FlightDeckSession, PlanetaryReference, SsiClipShape, SsiClipVolume, SsiMode,
    TelemetrySourceMode,
};
use flightdeck_map::airspace::catalog;
use world::surveillance::{AddressNamespace, EmitterCategory};

type R = Result<(), Box<dyn std::error::Error>>;

#[test]
fn ssi_clip_invariants_hold_across_full_zoom_and_shape_switch() -> R {
    let mut sess = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    for factor in [100.0, 0.0001, 2.0, f64::NAN, -5.0] {
        assert!(
            sess.ssi_apply_intent_json(&format!(
                r#"{{"type":"pinch_zoom","factor":{}}}"#,
                if factor.is_finite() {
                    factor.to_string()
                } else {
                    "null".to_owned()
                }
            )) || !factor.is_finite()
        );
        let f = sess.ssi_render_frame(1_000);
        assert!((f.physical_radius_m - SSI_PHYSICAL_RADIUS_M).abs() < 1e-6);
        assert!((SSI_MIN_ZOOM_M_PER_M..=SSI_MAX_ZOOM_M_PER_M).contains(&f.zoom_scale_m_per_m));
        assert!((f.meters_per_world_meter - 1.0 / f.zoom_scale_m_per_m).abs() < 1e-12);
        assert!(
            matches!(f.clip_volume, SsiClipVolume::Spherical { radius_m } if (radius_m - SSI_PHYSICAL_RADIUS_M).abs() < 1e-6)
        );
    }
    assert!(sess.ssi_apply_intent_json(r#"{"type":"set_clip_shape","shape":"cylinder"}"#));
    let cyl = sess.ssi_render_frame(1_000);
    assert!(matches!(
        cyl.clip_volume,
        SsiClipVolume::Cylindrical { radius_m, half_height_m }
            if (radius_m - 0.175).abs() < 1e-6 && half_height_m > 0.0 && half_height_m < radius_m
    ));
    assert!(!cyl.opaque_environment);
    assert_eq!(cyl.mode, SsiMode::FloatingGlobe);
    assert!(!sess.ssi_apply_intent_json(r#"{"type":"unknown_intent"}"#));
    assert!(matches!(SsiClipShape::Cylinder, SsiClipShape::Cylinder));
    Ok(())
}

#[test]
fn ssi_zoom_reaches_whole_earth_and_local_runway_with_locked_bubble() -> R {
    const EARTH_MEAN_RADIUS_M: f64 = 6_371_008.8;
    let whole_earth_scale = EARTH_MEAN_RADIUS_M / f64::from(SSI_PHYSICAL_RADIUS_M);
    let mut sess = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;

    // Pinch-out zoom reaches beyond whole-Earth scale (~36.4M m/m) and clamps at 45M m/m.
    for _ in 0..4 {
        assert!(sess.ssi_apply_intent_json(r#"{"type":"pinch_zoom","factor":0.25}"#));
    }
    let globe = sess.ssi_render_frame(1_000);
    assert!((globe.physical_radius_m - SSI_PHYSICAL_RADIUS_M).abs() < 1e-6);
    assert!(globe.zoom_scale_m_per_m >= whole_earth_scale);
    assert!((globe.zoom_scale_m_per_m - SSI_MAX_ZOOM_M_PER_M).abs() < 1e-6);
    assert!(globe.zoom_scale_m_per_m * f64::from(SSI_PHYSICAL_RADIUS_M) > EARTH_MEAN_RADIUS_M);

    // Pinch-in reaches local runway/d-TPP scale (1,500 m/m -> 262.5 m bubble radius).
    assert!(sess.ssi_apply_intent_json(r#"{"type":"pinch_zoom","factor":100000.0}"#));
    let local = sess.ssi_render_frame(1_010);
    assert!((local.physical_radius_m - SSI_PHYSICAL_RADIUS_M).abs() < 1e-6);
    assert!((local.zoom_scale_m_per_m - SSI_MIN_ZOOM_M_PER_M).abs() < 1e-6);
    assert!((local.zoom_scale_m_per_m - 1_500.0).abs() < 1e-6);
    assert!((local.meters_per_world_meter - 1.0 / 1_500.0).abs() < 1e-12);
    assert!(local.edge_fade_active);
    assert!(!globe.edge_fade_active);
    Ok(())
}

#[test]
fn ssi_anchor_orientation_deadzone_and_3s_focus_return() -> R {
    let mut sess = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    sess.set_source_mode(TelemetrySourceMode::Gdl90Live);
    let own = Gdl90ParticipantReport {
        namespace: AddressNamespace::Icao,
        address: 0x00AD_99B0,
        latitude_deg: 40.6895,
        longitude_deg: -74.1745,
        pressure_altitude_ft: Some(3_000),
        track_or_heading_deg: Some(90.0),
        horizontal_speed_kt: Some(115.0),
        vertical_speed_fpm: Some(0.0),
        airborne: true,
        nic: 9,
        nac_p: 9,
        emitter_category: Some(EmitterCategory::LightAircraft),
        callsign: Some("N9758H".to_owned()),
        traffic_alert: false,
    };
    sess.ingest_gdl90_bytes(&encode_participant_frame(0x0A, &own), 1_000);
    let initial = sess.ssi_render_frame(1_010);
    assert_eq!(initial.anchor_offset_cabin_m, SSI_DEFAULT_ANCHOR_CABIN_M);
    let expected = flightdeck_core::HwdCockpitConfig::default().ssi_anchor_offset_cabin_m();
    for (a, b) in initial.anchor_offset_cabin_m.iter().zip(expected.iter()) {
        assert!((a - b).abs() < 1e-5, "anchor mismatch {a} vs {b}");
    }
    assert_eq!(initial.orientation_mode, SsiOrientationMode::NorthUp);
    assert!(initial.effective_map_bearing_deg.abs() < 0.5);
    assert!(!initial.is_manually_rotated);

    // Switch to HeadingUp (`90°`) to verify deadzone, manual rotation, and 3s auto-return.
    assert!(sess.ssi_apply_intent_json(r#"{"type":"toggle_orientation_mode"}"#));
    let hdg_up = sess.ssi_render_frame(1_015);
    assert_eq!(hdg_up.orientation_mode, SsiOrientationMode::HeadingUp);
    assert!((hdg_up.effective_map_bearing_deg - 90.0).abs() < 0.5);

    assert!(sess.ssi_apply_intent_json(r#"{"type":"two_hand_rotate","delta_yaw_deg":8.0}"#));
    assert!(!sess.ssi_render_frame(1_020).is_manually_rotated);
    assert!(sess.ssi_apply_intent_json(r#"{"type":"end_rotate_gesture"}"#));
    assert!(sess.ssi_apply_intent_json(r#"{"type":"two_hand_rotate","delta_yaw_deg":32.0}"#));
    let rot = sess.ssi_render_frame(1_030);
    assert!(rot.is_manually_rotated && (rot.effective_map_bearing_deg - 110.0).abs() < 0.5);
    assert!(sess.ssi_apply_intent_json(r#"{"type":"end_rotate_gesture"}"#));
    assert!(
        sess.ssi_apply_intent_json(
            r#"{"type":"pan_geo","delta_east_m":500.0,"delta_north_m":0.0}"#
        )
    );
    assert!(sess.ssi_apply_intent_json(
        r#"{"type":"set_interaction_focus","focused":false,"gesture_active":false}"#
    ));
    for _ in 0..10 {
        sess.ssi_step(0.2);
    }
    assert!(sess.ssi_render_frame(3_030).is_manually_rotated);
    for _ in 0..16 {
        sess.ssi_step(0.25);
    }
    sess.ingest_gdl90_bytes(&encode_participant_frame(0x0A, &own), 7_020);
    let back = sess.ssi_render_frame(7_030);
    assert!(!back.is_manually_rotated && back.follow_ownship);
    assert!((back.effective_map_bearing_deg - 90.0).abs() < 0.5);
    assert!(sess.ssi_apply_intent_json(r#"{"type":"toggle_orientation_mode"}"#));
    let north = sess.ssi_render_frame(7_040);
    assert_eq!(north.orientation_mode, SsiOrientationMode::NorthUp);
    assert!(north.effective_map_bearing_deg.abs() < 0.5);
    Ok(())
}

#[test]
fn ssi_anchor_is_30_deg_yaw_and_two_hand_tilt_returns_after_3s() -> R {
    let mut sess = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    let cfg = flightdeck_core::HwdCockpitConfig::default();
    assert!((cfg.ssi_pitch_deg - (-25.0)).abs() < 1e-5);
    assert!((cfg.ssi_yaw_deg - 30.0).abs() < 1e-5);
    assert!((cfg.ssi_distance_m - 0.78).abs() < 1e-5);
    let expected = cfg.ssi_anchor_offset_cabin_m();
    for (a, b) in SSI_DEFAULT_ANCHOR_CABIN_M.iter().zip(expected.iter()) {
        assert!(
            (a - b).abs() < 1e-5,
            "30-deg yaw anchor mismatch {a} vs {b}"
        );
    }

    // Deadzone snap-back below 8°.
    assert!(sess.ssi_apply_intent_json(r#"{"type":"two_hand_tilt","delta_tilt_deg":6.0}"#));
    assert!(sess.ssi_render_frame(1_000).manual_tilt_offset_deg.abs() < 1e-5);
    assert!(sess.ssi_apply_intent_json(r#"{"type":"end_tilt_gesture"}"#));
    assert!(sess.ssi_render_frame(1_010).manual_tilt_offset_deg.abs() < 1e-5);

    // Unlock and clamp to [-45°, +45°].
    assert!(sess.ssi_apply_intent_json(r#"{"type":"two_hand_tilt","delta_tilt_deg":20.0}"#));
    let tilted = sess.ssi_render_frame(1_020);
    assert!((tilted.manual_tilt_offset_deg - 12.0).abs() < 1e-4);
    assert!(sess.ssi_apply_intent_json(r#"{"type":"two_hand_tilt","delta_tilt_deg":90.0}"#));
    assert!((sess.ssi_render_frame(1_030).manual_tilt_offset_deg - 45.0).abs() < 1e-4);
    assert!(sess.ssi_apply_intent_json(r#"{"type":"end_tilt_gesture"}"#));

    // Focus loss for < 3s holds tilt; after 3s returns smoothly to 0°.
    assert!(sess.ssi_apply_intent_json(
        r#"{"type":"set_interaction_focus","focused":false,"gesture_active":false}"#
    ));
    for _ in 0..10 {
        sess.ssi_step(0.2);
    }
    assert!((sess.ssi_render_frame(3_030).manual_tilt_offset_deg - 45.0).abs() < 1e-4);
    for _ in 0..16 {
        sess.ssi_step(0.25);
    }
    assert!(sess.ssi_render_frame(7_030).manual_tilt_offset_deg.abs() < 1e-4);

    // ToggleOrientationMode and RecenterOwnship reset manual tilt immediately.
    assert!(sess.ssi_apply_intent_json(r#"{"type":"two_hand_tilt","delta_tilt_deg":-28.0}"#));
    assert!((sess.ssi_render_frame(7_040).manual_tilt_offset_deg - (-20.0)).abs() < 1e-4);
    assert!(sess.ssi_apply_intent_json(r#"{"type":"toggle_orientation_mode"}"#));
    assert!(sess.ssi_render_frame(7_050).manual_tilt_offset_deg.abs() < 1e-5);
    assert!(sess.ssi_apply_intent_json(r#"{"type":"two_hand_tilt","delta_tilt_deg":25.0}"#));
    assert!(sess.ssi_apply_intent_json(r#"{"type":"recenter_ownship"}"#));
    assert!(sess.ssi_render_frame(7_060).manual_tilt_offset_deg.abs() < 1e-5);
    Ok(())
}

#[test]
fn ssi_transitions_smoothly_between_floating_globe_and_vr_planning() -> R {
    let mut sess = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    assert!(sess.ssi_apply_intent_json(r#"{"type":"toggle_vr_planning"}"#));
    sess.ssi_step(0.15);
    let mid_low = sess.ssi_render_frame(1_000);
    assert!(mid_low.transition_t > 0.0 && mid_low.transition_t < 0.5);
    assert!(!mid_low.opaque_environment);
    assert!(!matches!(mid_low.clip_volume, SsiClipVolume::Unbounded));

    sess.ssi_step(0.15);
    let mid_high = sess.ssi_render_frame(1_150);
    assert!(mid_high.transition_t >= 0.5 && mid_high.transition_t < 1.0);
    assert!(mid_high.opaque_environment);

    sess.ssi_step(0.25);
    let vr = sess.ssi_render_frame(1_400);
    assert_eq!(vr.mode, SsiMode::VrPlanning);
    assert_eq!(vr.transition_t, 1.0);
    assert!(vr.opaque_environment);
    assert_eq!(vr.clip_volume, SsiClipVolume::Unbounded);

    assert!(sess.ssi_apply_intent_json(r#"{"type":"toggle_vr_planning"}"#));
    for _ in 0..4 {
        sess.ssi_step(0.2);
    }
    let back = sess.ssi_render_frame(2_200);
    assert_eq!(back.mode, SsiMode::FloatingGlobe);
    assert_eq!(back.transition_t, 0.0);
    assert!(!back.opaque_environment);
    assert!(matches!(back.clip_volume, SsiClipVolume::Spherical { .. }));
    Ok(())
}

#[test]
fn ssi_projects_panel_traffic_route_airspace_plate_quad_and_suppresses_internet() -> R {
    let mut sess = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    sess.set_source_mode(TelemetrySourceMode::Gdl90Live);
    let own = Gdl90ParticipantReport {
        namespace: AddressNamespace::Icao,
        address: 0x00AD_99B0,
        latitude_deg: 40.6895,
        longitude_deg: -74.1745,
        pressure_altitude_ft: Some(3_000),
        track_or_heading_deg: Some(90.0),
        horizontal_speed_kt: Some(115.0),
        vertical_speed_fpm: Some(0.0),
        airborne: true,
        nic: 9,
        nac_p: 9,
        emitter_category: Some(EmitterCategory::LightAircraft),
        callsign: Some("N9758H".to_owned()),
        traffic_alert: false,
    };
    sess.ingest_gdl90_bytes(&encode_participant_frame(0x0A, &own), 1_000);
    let gdl_tgt = Gdl90ParticipantReport {
        address: 0x00A1_2345,
        latitude_deg: 40.7050,
        longitude_deg: -74.1500,
        pressure_altitude_ft: Some(3_500),
        callsign: Some("GDL123".to_owned()),
        ..own
    };
    sess.ingest_gdl90_bytes(&encode_participant_frame(0x14, &gdl_tgt), 1_010);
    let inet = br#"{"ac":[{"hex":"f00123","flight":"NET999  ","lat":40.71,"lon":-74.16,"alt_baro":4000,"gs":200.0,"track":90.0,"type":"adsb_icao","nic":8,"nac_p":9,"seen_pos":0.5}]}"#;
    assert_eq!(sess.ingest_internet_adsb_json(inet, 1_020), 1);
    let json = r#"{"type":"set_pinned_plate_quad","corners":[[40.69,-74.18],[40.69,-74.16],[40.67,-74.16],[40.67,-74.18]]}"#;
    assert!(sess.ssi_apply_intent_json(json));
    sess.set_suppress_internet_adsb_in_xr(true);
    sess.airspace_mut().extend_volumes(vec![test_class_d()?])?;
    assert!(
        sess.ssi_apply_intent_json(
            r#"{"type":"pan_geo","delta_east_m":500.0,"delta_north_m":0.0}"#
        )
    );
    let f = sess.ssi_render_frame(1_050);
    assert!(!f.follow_ownship);
    assert!(f.ownship_marker.is_some());
    assert!(f.traffic_markers.iter().all(|t| t.address_hex != "F00123"));
    assert!(f.traffic_markers.iter().any(|t| t.address_hex == "A12345"));
    assert!(!f.airspace_rings.is_empty());
    assert!(f.plate_quad_enu_m.is_some());
    assert!(sess.ssi_apply_intent_json(r#"{"type":"recenter_ownship"}"#));
    assert!(sess.ssi_render_frame(1_060).follow_ownship);
    Ok(())
}

fn test_class_d() -> Result<flightbag_core::AirspaceVolume, Box<dyn std::error::Error>> {
    let kewr = world_core::GeodeticPosition::wgs84(40.6895, -74.1745, 0.0);
    Ok(flightbag_core::AirspaceVolume {
        airspace_key: "TEST-KEWR-D".to_owned(),
        ident: "KEWR".to_owned(),
        name: "TEST CLASS D".to_owned(),
        sector: None,
        classification: flightbag_core::AirspaceClassification::Controlled {
            class: flightbag_core::ControlledAirspaceClass::ClassD,
            local_type: flightbag_core::ControlledLocalType::ClassD,
        },
        lower: flightbag_core::VerticalLimit::SURFACE,
        upper: flightbag_core::VerticalLimit::msl_ft(2_500),
        hours_of_use: None,
        controlling_agency: None,
        polygons: vec![catalog::circle_polygon(kewr, 5_000.0, 20)?],
    })
}

#[test]
fn ssi_anchors_route_geometry_at_ground_datum_below_airborne_ownship() -> R {
    use flightdeck_core::ssi::{SsiFrameInput, SsiState, build_ssi_frame};
    use flightdeck_ownship::telemetry::{OwnshipState, RouteWaypoint};

    let own_alt_m = 3_000.0 * 0.3048;
    let mut state = SsiState::new();
    state.sync_ownship_center(40.6895, -74.1745, own_alt_m);
    let own = OwnshipState {
        latitude_deg: Some(40.6895),
        longitude_deg: Some(-74.1745),
        gnss_altitude_m: Some(own_alt_m),
        gnss_valid: true,
        ..OwnshipState::default()
    };
    let route = vec![
        RouteWaypoint {
            ident: "KEWR".to_owned(),
            latitude_deg: 40.6895,
            longitude_deg: -74.1745,
            has_coords: true,
            altitude_constraint: None,
        },
        RouteWaypoint {
            ident: "SBJ".to_owned(),
            latitude_deg: 40.5830,
            longitude_deg: -74.7418,
            has_coords: true,
            altitude_constraint: None,
        },
    ];
    let frame = build_ssi_frame(&SsiFrameInput {
        state: &state,
        planet: &PlanetaryReference::earth_wgs84_egm96(),
        ownship: &own,
        route_waypoints: &route,
        traffic: &[],
        airspaces: &[],
    });
    let own_marker = frame.ownship_marker.ok_or("missing ownship marker")?;
    assert!(
        own_marker.enu_m[2].abs() < 1.0,
        "ownship marker should stay near local ENU origin z=0, got {}",
        own_marker.enu_m[2]
    );
    assert_eq!(frame.waypoint_markers.len(), 2);
    assert_eq!(frame.route_segments_enu_m.len(), 1);
    for wp in &frame.waypoint_markers {
        assert!(
            wp.enu_m[2] < -800.0,
            "route waypoint {} must sit at ground datum below 3000 ft ownship, got {}",
            wp.ident,
            wp.enu_m[2]
        );
    }
    for seg in &frame.route_segments_enu_m {
        assert!(seg[0][2] < -800.0 && seg[1][2] < -800.0);
    }
    Ok(())
}
