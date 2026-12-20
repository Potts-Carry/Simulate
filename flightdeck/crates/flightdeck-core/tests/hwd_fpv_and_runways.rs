//! Tests for #129: attitude-aided FPV velocity lead, deduplicated flat extended runway
//! centerlines with zero default HITS gates, and centralized `HwdCockpitConfig`.

use std::error::Error;

use flightdeck_core::terrain::runways::{
    RunwayEyeAnchor, resolve_approach_and_overlays_with_active,
};
use flightdeck_core::{
    DEFAULT_SSI_ANCHOR_CABIN_M, FPM_TO_MPS, FlightDeckSession, HwdCockpitConfig, KNOTS_TO_MPS,
    OwnshipSensorFusion, OwnshipState, PlanetaryReference, TelemetryGroup, TelemetrySourceMode,
};
use world_core::DecimalYear;

fn make_crabbed_ownship() -> OwnshipState {
    let mut own = OwnshipState {
        latitude_deg: Some(40.6895),
        longitude_deg: Some(-74.1745),
        gnss_altitude_m: Some(900.0),
        gnss_valid: true,
        ground_speed_kt: Some(120.0),
        ground_track_true_deg: Some(90.0),
        ground_vector_valid: true,
        vertical_speed_fpm: Some(0.0),
        magnetic_heading_deg: Some(80.0),
        true_heading_deg: Some(80.0),
        magnetic_variation_deg_east: Some(0.0),
        pitch_deg: Some(2.0),
        roll_deg: Some(0.0),
        ..OwnshipState::default()
    };
    for grp in [
        TelemetryGroup::Position,
        TelemetryGroup::GeometricAltitude,
        TelemetryGroup::GroundVector,
        TelemetryGroup::VerticalSpeed,
        TelemetryGroup::Attitude,
    ] {
        own.clock.mark(grp, 1_000);
    }
    own
}

#[test]
fn fpv_velocity_lead_tracks_pitch_and_bank_under_80ms_and_preserves_crab() {
    let earth = PlanetaryReference::earth_wgs84_egm96();
    let epoch = DecimalYear::from_unix_seconds(1_782_000_000);
    let mut fusion = OwnshipSensorFusion::new();

    // Steady level flight with +10° crosswind crab (heading 080°T, track 090°T, pitch 2°).
    let mut own = make_crabbed_ownship();
    fusion.observe_external_kinematics(&own, &earth, 1_000);

    // At t = 1_020 ms (zero attitude delta), steady crosswind crab angle (+10°) is preserved exactly.
    let steady =
        fusion.resolve_ownship(&own, TelemetrySourceMode::ConnextLive, epoch, &earth, 1_020);
    assert!(
        (steady.ground_track_true_deg.unwrap_or(0.0) - 90.0).abs() < 0.05,
        "crab angle drifted: {:?}",
        steady.ground_track_true_deg
    );
    assert!(steady.vertical_speed_fpm.unwrap_or(999.0).abs() < 5.0);

    // 50 Hz AHRS ramps pitch-up (+6°) and heading turn (+5°) over 1_020..1_060 ms while GNSS stays at 1_000 ms.
    for (t_ms, pitch, hdg, roll) in [
        (1_020_u64, 4.0, 81.7, 10.0),
        (1_040_u64, 6.0, 83.4, 15.0),
        (1_060_u64, 8.0, 85.0, 20.0),
    ] {
        own.pitch_deg = Some(pitch);
        own.magnetic_heading_deg = Some(hdg);
        own.true_heading_deg = Some(hdg);
        own.roll_deg = Some(roll);
        own.clock.mark(TelemetryGroup::Attitude, t_ms);
        fusion.observe_external_kinematics(&own, &earth, t_ms);
    }

    let lead = fusion.resolve_ownship(&own, TelemetrySourceMode::ConnextLive, epoch, &earth, 1_075);
    let led_trk = lead.ground_track_true_deg.unwrap_or(0.0);
    assert!(
        (led_trk - 95.0).abs() < 1.2,
        "expected track to lead to ~95° preserving 10° crab within 75 ms, got {led_trk:.2}"
    );
    let gs_mps = 120.0 * KNOTS_TO_MPS;
    let led_fpa =
        libm::atan2(lead.vertical_speed_fpm.unwrap_or(0.0) * FPM_TO_MPS, gs_mps).to_degrees();
    assert!(
        led_fpa > 2.5,
        "expected positive FPA lead within 75 ms of pitch-up, got {led_fpa:.2}°"
    );

    // When next GNSS/velocity packet confirms steady state at 1_100 ms and AHRS levels off, output settles accurately.
    own.ground_track_true_deg = Some(95.0);
    own.vertical_speed_fpm = Some(600.0);
    own.clock.mark(TelemetryGroup::GroundVector, 1_100);
    own.clock.mark(TelemetryGroup::VerticalSpeed, 1_100);
    for t_ms in [1_080_u64, 1_100, 1_120, 1_140, 1_160] {
        own.clock.mark(TelemetryGroup::Attitude, t_ms);
        fusion.observe_external_kinematics(&own, &earth, t_ms);
    }
    let settled =
        fusion.resolve_ownship(&own, TelemetrySourceMode::ConnextLive, epoch, &earth, 1_160);
    assert!(
        (settled.ground_track_true_deg.unwrap_or(0.0) - 95.0).abs() < 1.0,
        "expected settled track ~95°, got {:?}",
        settled.ground_track_true_deg
    );
    assert!(
        (settled.vertical_speed_fpm.unwrap_or(0.0) - 600.0).abs() < 150.0,
        "expected settled VSI ~600 fpm, got {:?}",
        settled.vertical_speed_fpm
    );
}

#[test]
fn hud_kewr_runways_dedup_flat_centerlines_and_gate_hits_to_active_approach()
-> Result<(), Box<dyn Error>> {
    let earth = PlanetaryReference::earth_wgs84_egm96();
    let own = OwnshipState {
        latitude_deg: Some(40.7000),
        longitude_deg: Some(-74.0200),
        gnss_altitude_m: Some(600.0),
        gnss_valid: true,
        ground_speed_kt: Some(110.0),
        ground_track_true_deg: Some(250.0),
        ground_vector_valid: true,
        ..OwnshipState::default()
    };
    let own_flat = earth.geodetic_from_datum(40.7000, -74.0200, 0.0);
    let eye = RunwayEyeAnchor {
        latitude_deg: 40.7000,
        longitude_deg: -74.0200,
        altitude_datum_m: 600.0,
        onboard_dem_datum_m: None,
    };

    let (default_ov, _) =
        resolve_approach_and_overlays_with_active(&own, &earth, &own_flat, 600.0, eye, None, None);
    assert!(
        !default_ov.is_empty(),
        "expected nearby Hudson/KEWR runways"
    );
    assert!(default_ov.len() <= HwdCockpitConfig::default().runway_max_count);
    for ov in &default_ov {
        assert!(
            ov.glideslope_gates_enu_m.is_empty(),
            "unexpected default HITS gates on {}",
            ov.label
        );
        let [[_, _, z0], [_, _, z1]] = ov.centerline_enu_m;
        let dz = (z0 - z1).abs();
        assert!(
            dz < 0.01,
            "extended centerline for {} must be flat, got dz={dz:.3} m",
            ov.label
        );
    }

    let (active_ov, _) = resolve_approach_and_overlays_with_active(
        &own,
        &earth,
        &own_flat,
        600.0,
        eye,
        Some("KEWR"),
        Some(("KEWR", "22L")),
    );
    let with_hits: Vec<_> = active_ov
        .iter()
        .filter(|ov| !ov.glideslope_gates_enu_m.is_empty())
        .collect();
    assert_eq!(
        with_hits.len(),
        1,
        "expected HITS gates on exactly one runway end"
    );
    assert_eq!(
        with_hits.first().map(|ov| ov.label.as_str()),
        Some("KEWR RWY 22L")
    );
    Ok(())
}

#[test]
fn hwd_cockpit_config_defaults_and_ssi_anchor_match() -> Result<(), Box<dyn Error>> {
    let cfg = HwdCockpitConfig::default();
    let anchor = cfg.ssi_anchor_offset_cabin_m();
    for (a, b) in anchor.iter().zip(DEFAULT_SSI_ANCHOR_CABIN_M.iter()) {
        assert!((a - b).abs() < 1e-5, "anchor mismatch {a} vs {b}");
    }
    assert_eq!(cfg.ownship_silhouette_norm.len(), 18);
    let nose = cfg
        .ownship_silhouette_norm
        .first()
        .copied()
        .ok_or("missing nose vertex")?;
    assert!(nose[0].abs() < 1e-6);
    assert!((nose[1] + 1.0).abs() < 1e-6);
    let sess = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    let json = sess.hwd_config_json();
    let roundtrip: HwdCockpitConfig = serde_json::from_str(&json)?;
    assert_eq!(roundtrip, cfg);
    Ok(())
}
