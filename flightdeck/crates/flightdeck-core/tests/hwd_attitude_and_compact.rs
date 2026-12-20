//! Tests enforcing single-source HWD attitude ownership, live heading/attitude tracking,
//! and restored original `indicate-instrument-hmd` compact off-axis HWD (with miniature AI).

use flightdeck_core::gdl90::{Gdl90ParticipantReport, encode_participant_frame};
use flightdeck_core::{FlightDeckSession, HeadPose, PlanetaryReference, TelemetrySourceMode};
use world::surveillance::{AddressNamespace, EmitterCategory};

type R = Result<(), Box<dyn std::error::Error>>;

fn make_ownship(heading_deg: f64) -> Gdl90ParticipantReport {
    Gdl90ParticipantReport {
        namespace: AddressNamespace::Icao,
        address: 0x00AD_99B0,
        latitude_deg: 40.6895,
        longitude_deg: -74.1745,
        pressure_altitude_ft: Some(3_000),
        track_or_heading_deg: Some(heading_deg),
        horizontal_speed_kt: Some(115.0),
        vertical_speed_fpm: Some(250.0),
        airborne: true,
        nic: 9,
        nac_p: 9,
        emitter_category: Some(EmitterCategory::LightAircraft),
        callsign: Some("N9758H".to_owned()),
        traffic_alert: false,
    }
}

fn mean_stroke_azimuth_deg(strokes: &[[[f32; 3]; 2]]) -> f32 {
    let mut sum_e = 0.0_f32;
    let mut sum_n = 0.0_f32;
    for [a, b] in strokes {
        let mid_e = 0.5 * (a[0] + b[0]);
        let mid_n = 0.5 * (a[1] + b[1]);
        let mid_u = 0.5 * (a[2] + b[2]);
        if mid_u.abs() > 0.08 {
            sum_e += mid_e;
            sum_n += mid_n;
        }
    }
    sum_e.atan2(sum_n).to_degrees().rem_euclid(360.0)
}

#[test]
fn forward_hwd_tracks_heading_and_compact_uses_original_mini_ai_without_3d_duplicates() -> R {
    let mut sess = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    sess.set_source_mode(TelemetrySourceMode::Gdl90Live);
    sess.ingest_gdl90_bytes(&encode_participant_frame(0x0A, &make_ownship(20.0)), 1_000);
    let fwd_north = sess.render_frame(1_010)?;
    assert!(!fwd_north.instruments.hwd_compact_mode);
    assert!(!fwd_north.instruments.hwd_3d_strokes_enu.is_empty());
    let az_20 = mean_stroke_azimuth_deg(&fwd_north.instruments.hwd_3d_strokes_enu);

    sess.ingest_gdl90_bytes(&encode_participant_frame(0x0A, &make_ownship(110.0)), 1_100);
    let fwd_east = sess.render_frame(1_110)?;
    let az_110 = mean_stroke_azimuth_deg(&fwd_east.instruments.hwd_3d_strokes_enu);
    let delta = ((az_110 - az_20 + 540.0) % 360.0) - 180.0;
    assert!(
        (delta - 90.0).abs() < 15.0,
        "expected pitch ladder azimuth to shift ~90°, got az_20={az_20:.1}° az_110={az_110:.1}° (delta={delta:.1}°)"
    );

    sess.set_head_pose(HeadPose {
        yaw_rad: 45.0_f32.to_radians(),
        pitch_rad: 0.0,
        roll_rad: 0.0,
    });
    let side = sess.render_frame(1_120)?;
    assert!(side.instruments.hwd_compact_mode);
    assert!(
        !side.instruments.hwd_3d_strokes_enu.is_empty(),
        "compact off-axis HWD must keep 360-degree horizon compass / direction indicator visible"
    );
    let as_ascii = String::from_utf8_lossy(&side.instruments.hwd_overlay_scene);
    assert!(as_ascii.contains("AIRCRAFT ATTITUDE"));
    assert!(as_ascii.contains("NOSE"));
    Ok(())
}
