//! Exercise the complete panel to Indicate path, including source selection.
use crate::{
    AttitudeFusionMode, FlightDeckSession, PlanetaryReference, TelemetrySourceMode,
    build_aircraft_state,
};
use flightdeck_link::connext::{
    auth, encode_ahrs_record, encode_control_record, encode_data_record,
};
use indicate_instrument_state::{AircraftState, TurnBasis};
use serde_json::{Value, json};
type Test = Result<(), Box<dyn std::error::Error>>;

fn live() -> Result<FlightDeckSession, flightdeck_ownship::error::FlightDeckError> {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    Ok(s)
}

fn feed(s: &mut FlightDeckSession, t: u64, heading: f64, w3: i16, w5: i16) {
    let mut packet = encode_ahrs_record(heading, 2., -3.);
    packet.splice(18..20, w3.to_le_bytes());
    packet.splice(22..24, w5.to_le_bytes());
    s.ingest_connext_bytes(&packet, t);
}

fn state(s: &mut FlightDeckSession, t: u64) -> AircraftState {
    build_aircraft_state(&s.local_ownship(t), t, &s.planet, false)
}

fn turn(s: &mut FlightDeckSession, t: u64) -> Result<f32, &'static str> {
    let a = state(s, t);
    assert!(a.valid.turn, "missing heading rate at {t}");
    let turn = a.dynamics.data.and_then(|d| d.turn).ok_or("missing turn")?;
    assert_eq!(turn.basis, TurnBasis::HeadingRate);
    Ok(turn.rate_rps.to_degrees())
}

fn absent(s: &mut FlightDeckSession, t: u64) {
    let a = state(s, t);
    assert!(!a.valid.turn && !a.valid.slip && a.dynamics.data.is_none());
}

// Qualify a new connection, with the final four records identical to a rewarm.
fn qualify(s: &mut FlightDeckSession, start: u64, heading: f64, step: f64) {
    for i in 0..7 {
        feed(
            s,
            start + i * 200,
            (heading - (7 - i) as f64 * step).rem_euclid(360.),
            -6,
            12000,
        );
        absent(s, start + i * 200);
    }
    warm(s, start + 1400, heading, step);
}

fn warm(s: &mut FlightDeckSession, start: u64, heading: f64, step: f64) {
    for i in 0..=3 {
        feed(
            s,
            start + i * 200,
            (heading + i as f64 * step).rem_euclid(360.),
            -6,
            if i == 3 { -12000 } else { 12000 },
        );
        if i < 3 {
            absent(s, start + i * 200);
        }
    }
}

#[test]
fn heading_wrap_reversal_and_irregular_filter() -> Test {
    let mut s = live()?;
    qualify(&mut s, 100, 355., 2.);
    assert!((turn(&mut s, 2100)? - 10.).abs() < 0.05);
    feed(&mut s, 2225, 1.25, 9, 0);
    feed(&mut s, 2475, 358.75, 20, 320);
    let filtered = turn(&mut s, 2475)?;
    assert!(filtered > 2.1 && filtered < 9.9);
    assert_eq!(filtered, turn(&mut s, 2520)?);
    assert_eq!(state(&mut s, 2520).dynamics.age_ms, Some(45.));
    for i in 1..=4 {
        feed(&mut s, 2475 + i * 200, 358.75 - 2.5 * i as f64, 20, 320);
    }
    assert!(turn(&mut s, 3275)? < -12.);
    Ok(())
}

#[test]
fn staging_only_signed_unadjusted_force() -> Test {
    let mut s = live()?;
    for i in 0..31 {
        let w3 = if i == 30 { 91 } else { -17 };
        let t = 200 * i;
        feed(&mut s, t, 20. + i as f64 * 0.6, w3, 77);
        if i < 10 {
            absent(&mut s, t);
            continue;
        }
        let a = state(&mut s, t);
        let d = a.dynamics.data.ok_or("no dynamics group")?;
        assert_eq!(a.valid.slip, cfg!(feature = "staging-env"));
        #[cfg(feature = "staging-env")]
        assert!((d.lateral_mps2.ok_or("no slip")? - f32::from(w3) * 0.00980665).abs() < 1e-6);
        #[cfg(not(feature = "staging-env"))]
        assert_eq!(d.lateral_mps2, None);
    }
    Ok(())
}

#[test]
fn broken_turn_needs_a_new_window() -> Test {
    let mut s = live()?;
    qualify(&mut s, 0, 10., 1.);
    assert!(turn(&mut s, 2500)? > 4.);
    absent(&mut s, 2501);
    warm(&mut s, 2501, 14., -1.);
    assert!((turn(&mut s, 3101)? + 5.).abs() < 0.05);
    feed(&mut s, 3101, 10., 5, 5);
    assert!(turn(&mut s, 3101)? < -4.);
    feed(&mut s, 3100, 9., 5, 5);
    absent(&mut s, 3102);
    Ok(())
}

#[test]
fn source_reset_and_damaged_attitude_withdraw_both() -> Test {
    for i in 0..5 {
        let mut s = live()?;
        let t = i * 600 + 400;
        qualify(&mut s, t - 400, 20., 1.);
        let t = t + 1400;
        assert!(turn(&mut s, t + 200)? > 4.);
        match i {
            0 => s.reset_connext(),
            1 => {
                s.set_source_mode(TelemetrySourceMode::Gdl90Live);
                s.set_source_mode(TelemetrySourceMode::ConnextLive);
            }
            2 => s.set_attitude_fusion_mode(AttitudeFusionMode::OwnImuPrimary),
            3 => {
                s.ingest_connext_bytes(&encode_data_record(12, 0, 33, 0, &[1; 16]), t + 220);
            }
            _ => {
                s.ingest_connext_bytes(&encode_data_record(12, 0, 33, 0, &[1; 7]), t + 220);
            }
        }
        absent(&mut s, t + 230);
        feed(&mut s, t + 400, 97., 7, 2);
        absent(&mut s, t + 400);
    }
    Ok(())
}

fn status(s: &FlightDeckSession, t: u64) -> Value {
    serde_json::from_str(&s.surveillance_and_panel_status_json_at(t)).unwrap_or_default()
}

fn notice(s: &FlightDeckSession, t: u64) -> Value {
    status(s, t)
        .get("panel_link_notice")
        .cloned()
        .unwrap_or_default()
}

fn connect(s: &mut FlightDeckSession, t: u64) {
    let mut bytes = encode_control_record(auth::GREETING_BODY);
    bytes.extend(encode_control_record(auth::DEVICE_COUNTER_BODY));
    bytes.extend(auth::encode_capability_record());
    s.ingest_connext_bytes(&bytes, t);
}

#[test]
fn loss_survives_transport_close_and_recovers_once() -> Test {
    let mut s = live()?;
    connect(&mut s, 100);
    s.ingest_connext_bytes(
        &encode_data_record(12, 2, 80, 4096, b"FPN/RP:F:FIX,N00000E000000"),
        200,
    );
    let version = status(&s, 200)
        .get("panel_route_version")
        .cloned()
        .unwrap_or_default();
    assert!(version.is_number());
    let previous = s.connext.last_panel_route().map(|(_, r)| r.clone());
    s.reset_connext();
    assert_eq!(notice(&s, 5199), Value::Null);
    assert_eq!(notice(&s, 5200), json!("Panel link lost"));
    // The retained comparison baseline survives. It is not a current-link route.
    assert_eq!(
        s.connext.last_panel_route().map(|(_, r)| r.clone()),
        previous
    );
    assert!(s.connext.route_version().is_none());
    assert_eq!(notice(&s, 11000), Value::Null);
    connect(&mut s, 12000);
    assert_eq!(notice(&s, 12001), Value::Null);
    assert_eq!(notice(&s, 17000), json!("Panel link lost"));
    feed(&mut s, 17001, 33., 1, 2);
    assert_eq!(notice(&s, 17002), Value::Null);
    Ok(())
}

#[test]
fn mixed_sources_require_fresh_window_and_plan_keeps_motion() -> Test {
    let mut s = live()?;
    s.set_attitude_fusion_mode(AttitudeFusionMode::PanelPlusImuGyro);
    qualify(&mut s, 100, 20., 1.);
    assert!(turn(&mut s, 2100)? > 4.);
    s.ingest_device_imu(
        crate::DeviceImuSample {
            gyro_screen_rps: Default::default(),
            specific_force_screen_g: Default::default(),
            magnetic_heading_deg: Some(45.),
        },
        2150,
    );
    feed(&mut s, 2300, 24., 5, 7);
    feed(&mut s, 2500, 25., 5, 7);
    absent(&mut s, 2500);
    warm(&mut s, 2810, 26., 1.);
    assert!(turn(&mut s, 3410)? > 4.);
    assert_eq!(s.ingest_xplane_udp_bytes(b"XATTTest,120,0,0", 3410), 1);
    absent(&mut s, 3410);
    warm(&mut s, 3610, 30., -1.);
    assert!(turn(&mut s, 4210)? < -4.);
    s.panel_sync_json(
        r#"{"new_plan":true,"manual":false,"automatic":false,"local":[],"history":[]}"#,
    );
    assert!(turn(&mut s, 4211)? < -4.);
    Ok(())
}

#[test]
fn observer_loss_and_stale_heading_time() -> Test {
    let mut s = live()?;
    feed(&mut s, 100, 3., 1, 0);
    feed(&mut s, 300, 4., 1, 0);
    assert_eq!(
        status(&s, 5300).get("panel_link_notice"),
        Some(&json!("Panel link lost"))
    );
    qualify(&mut s, 5500, 9., 1.);
    assert!(turn(&mut s, 7500)? > 4.);
    feed(&mut s, 6950, 55., 1, 0);
    feed(&mut s, 7000, 56., 1, 0);
    absent(&mut s, 7500);
    Ok(())
}

#[test]
fn first_late_poll_still_announces_once_and_preserves_silent_route() -> Test {
    let mut s = live()?;
    connect(&mut s, 10);
    s.ingest_connext_bytes(
        &encode_data_record(12, 2, 80, 4096, b"FPN/RP:F:FIX,N00000E000000"),
        100,
    );
    let before = status(&s, 100);
    let late = status(&s, 15100);
    assert_eq!(
        late.get("panel_link_notice"),
        Some(&json!("Panel link lost"))
    );
    assert_eq!(
        late.get("panel_route_version"),
        before.get("panel_route_version")
    );
    assert_eq!(late.get("panel_waypoints"), before.get("panel_waypoints"));
    assert_eq!(
        status(&s, 20200).get("panel_link_notice"),
        Some(&Value::Null)
    );
    assert_eq!(
        status(&s, 20300).get("panel_link_silent"),
        Some(&json!(true))
    );
    feed(&mut s, 20400, 0., 1, 9);
    assert_eq!(
        status(&s, 20400).get("panel_link_silent"),
        Some(&json!(false))
    );
    Ok(())
}

#[test]
fn burst_keeps_motion_but_snap_and_expiry_withdraw_it() -> Test {
    use indicate_instrument_state::{FreshnessPolicy, SignalStatus, resolve};
    let mut s = live()?;
    qualify(&mut s, 100, 0., 0.6);
    let a = state(&mut s, 2150);
    let data = resolve(&a, &FreshnessPolicy::default());
    assert_eq!(data.turn.rate_rps.status, SignalStatus::Valid);
    assert_eq!(
        data.slip_lat_mps2.status,
        if cfg!(feature = "staging-env") {
            SignalStatus::Valid
        } else {
            SignalStatus::Missing
        }
    );
    feed(&mut s, 2101, 2.4, 4, 2);
    assert!((turn(&mut s, 2151)? - 3.).abs() < 0.05);
    warm(&mut s, 2301, 160., -1.);
    assert!(turn(&mut s, 2901)? < -4.);
    assert!(s.local_ownship(3402).panel_dynamics.is_none());
    let failed = resolve(&state(&mut s, 3402), &FreshnessPolicy::default());
    assert_eq!(failed.turn.rate_rps.status, SignalStatus::Missing);
    assert_eq!(failed.slip_lat_mps2.status, SignalStatus::Missing);
    Ok(())
}

#[test]
fn failed_reopen_does_not_rearm_loss() -> Test {
    let mut s = live()?;
    connect(&mut s, 10);
    s.reset_connext();
    assert_eq!(
        status(&s, 5100).get("panel_link_notice"),
        Some(&json!("Panel link lost"))
    );
    for t in [5400, 9600] {
        s.reset_connext();
        s.ingest_connext_bytes(&encode_control_record(auth::GREETING_BODY), t);
    }
    assert_eq!(
        status(&s, 15000).get("panel_link_notice"),
        Some(&Value::Null)
    );
    Ok(())
}

#[test]
fn invalid_pitch_cannot_feed_dynamics_or_refresh_attitude() -> Test {
    let mut s = live()?;
    connect(&mut s, 0);
    qualify(&mut s, 100, 43., 1.);
    assert!(turn(&mut s, 2100)? > 4.);
    s.ingest_connext_bytes(&encode_ahrs_record(47., 111., 30.), 2300);
    absent(&mut s, 2300);
    assert_eq!(
        status(&s, 2300).pointer("/panel_gps/features/2100/age_ms"),
        Some(&json!(200))
    );
    feed(&mut s, 2500, 49., 2, 17);
    absent(&mut s, 2500);
    Ok(())
}

mod cadence;
mod timing;
