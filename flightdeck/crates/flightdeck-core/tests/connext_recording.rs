//! Independent cabin channel and timed panel status.
use flightdeck_core::{
    FlightDeckSession, PlanetaryReference, TelemetrySourceMode, connext::encode_data_record,
};
use serde_json::Value;

type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn cabin_without_location_cannot_drive_aircraft() -> Test {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    s.ingest_device_pressure(1013.25, 100);
    s.ingest_device_pressure(900., 90);
    s.ingest_device_pressure(f64::NAN, 120);
    let own = s.render_frame(150)?.ownship;
    assert_eq!(own.pressure_altitude_ft, None);
    assert_eq!(own.vertical_speed_fpm, None);
    assert!(!own.gnss_valid);
    let status: Value = serde_json::from_str(&s.surveillance_and_panel_status_json())?;
    assert_eq!(
        status
            .get("cabin_pressure_altitude_ft")
            .and_then(Value::as_f64),
        Some(0.)
    );
    assert_eq!(
        status.get("cabin_pressure_ms").and_then(Value::as_u64),
        Some(100)
    );
    Ok(())
}

#[test]
fn timeout_reaches_session_and_protects_probes() -> Test {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    let rmc = b"$GPRMC,120000,A,0000.0,N,00000.0,E,45,45,010126,0,W";
    s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, rmc), 100);
    s.tick_connext(250);
    let status: Value = serde_json::from_str(&s.surveillance_and_panel_status_json())?;
    assert_eq!(
        status.get("probes_allowed").and_then(Value::as_bool),
        Some(false)
    );
    assert_eq!(
        status.get("flight_phase").and_then(Value::as_str),
        Some("unknown")
    );
    assert!(s.render_frame(250)?.ownship.gnss_valid);
    Ok(())
}

#[test]
fn render_drains_timeout_without_a_second_transport_call() -> Test {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    let rmc = b"$GPRMC,120000,A,0000.0,N,00000.0,E,45,,010126,0,W\r\n";
    s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, rmc), 100);
    assert!(!s.render_pad_frame(249)?.ownship.gnss_valid);
    assert!(s.render_pad_frame(250)?.ownship.gnss_valid);
    assert!(!s.probes_allowed(250));
    Ok(())
}

fn taxi(s: &mut FlightDeckSession, now: u64, speed: Option<f64>) {
    s.ingest_device_gnss(
        flightdeck_core::DeviceGnssSample {
            latitude_deg: 0.,
            longitude_deg: 0.,
            gnss_altitude_m: 0.,
            pressure_altitude_ft: None,
            vertical_speed_fpm: None,
            ground_speed_kt: speed,
            ground_track_true_deg: Some(45.),
        },
        now,
    );
}

fn live() -> Result<FlightDeckSession, flightdeck_core::FlightDeckError> {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    Ok(s)
}

#[test]
fn never_seen_speed_disables_probe() -> Test {
    let mut s = live()?;
    taxi(&mut s, 1000, None);
    assert!(!s.probes_allowed(1000));
    Ok(())
}

#[test]
fn renders_cannot_renew_speed() -> Test {
    let mut s = live()?;
    for t in 1..=6 {
        taxi(&mut s, t * 1000, Some(15.));
    }
    assert!(s.probes_allowed(6000));
    for t in [8400, 9000] {
        s.render_pad_frame(t)?;
        assert!(s.probes_allowed(t));
    }
    for t in [9001, 16000] {
        s.render_pad_frame(t)?;
        assert!(!s.probes_allowed(t));
    }
    Ok(())
}

fn alternating_sources(panel: bool) -> Test {
    let mut s = live()?;
    let pressure = encode_data_record(12, 0, 34, 0, &0f32.to_le_bytes());
    for ms in (0..30000).step_by(40) {
        if ms % 1000 == 0 {
            let speed = if (3000..12000).contains(&ms) { 75 } else { 15 };
            if panel {
                let line = format!(
                    "$GPRMC,1200{:02},A,0000.0,N,00000.0,E,{speed},45,010126,0,W\r\n",
                    ms / 1000
                );
                s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, line.as_bytes()), ms);
            } else {
                taxi(&mut s, ms, Some(f64::from(speed)));
            }
        }
        s.ingest_connext_bytes(&pressure, ms);
        s.render_pad_frame(ms + 20)?;
    }
    let status: Value = serde_json::from_str(&s.surveillance_and_panel_status_json())?;
    let names: Vec<_> = status
        .pointer("/flight_events")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|e| e.get("kind")?.as_str())
        .filter(|n| matches!(*n, "takeoff" | "landing"))
        .collect();
    assert_eq!(names, ["takeoff", "landing"]);
    Ok(())
}

#[test]
fn alternating_ipad_gps() -> Test {
    alternating_sources(false)
}

#[test]
fn alternating_panel_gps() -> Test {
    alternating_sources(true)
}

#[test]
fn status_expires_without_another_observation() -> Test {
    let mut s = live()?;
    for t in 1..=6 {
        taxi(&mut s, t * 1000, Some(15.));
    }
    for now in [9000, 9001, 16000] {
        let status: Value = serde_json::from_str(&s.surveillance_and_panel_status_json_at(now))?;
        assert_eq!(
            status.get("speed_fresh").and_then(Value::as_bool),
            Some(now == 9000)
        );
        assert_eq!(s.probes_allowed(now), now == 9000);
    }
    Ok(())
}

#[test]
fn negative_device_speed_is_not_taxi() -> Test {
    let mut s = live()?;
    taxi(&mut s, 1000, Some(-1.));
    assert_eq!(s.render_pad_frame(1000)?.ownship.ground_speed_kt, None);
    Ok(())
}

#[test]
fn delayed_epoch_cannot_refresh_taxi_speed() -> Test {
    let mut s = live()?;
    let line = b"$GPRMC,120000,A,0000.0,N,00000.0,E,15,45,010126,0,W\r\n";
    s.ingest_connext_bytes(&encode_data_record(12, 2, 32, 0, line), 1000);
    s.tick_connext(11000);
    s.render_pad_frame(11000)?;
    assert!(!s.probes_allowed(11000));
    Ok(())
}

#[test]
fn pressure_climb_blocks_probes_with_steady_device_gps() -> Test {
    let mut s = live()?;
    for t in 0..=10 {
        let pressure = (t as f32 * 25.).to_le_bytes();
        s.ingest_connext_bytes(&encode_data_record(12, 0, 34, 0, &pressure), t * 1000);
        taxi(&mut s, t * 1000, Some(25.));
    }
    assert!(!s.probes_allowed(10000));
    Ok(())
}

#[test]
fn renders_cannot_renew_pressure_for_ground_dwell() -> Test {
    let mut s = live()?;
    s.ingest_connext_bytes(&encode_data_record(12, 0, 34, 0, &0f32.to_le_bytes()), 0);
    for now in [0, 2500] {
        s.ingest_device_gnss(
            flightdeck_core::DeviceGnssSample {
                latitude_deg: 0.,
                longitude_deg: 0.,
                gnss_altitude_m: f64::NAN,
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
                ground_speed_kt: Some(15.),
                ground_track_true_deg: Some(45.),
            },
            now,
        );
    }
    for t in [3000, 4000, 5000] {
        s.render_pad_frame(t)?;
    }
    assert!(!s.probes_allowed(5000));
    Ok(())
}
