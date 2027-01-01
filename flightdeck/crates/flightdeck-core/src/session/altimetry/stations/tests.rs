//! Count the actual scans in a session, independently of wall-clock performance.
use crate::{FlightDeckSession, PlanetaryReference, TelemetrySourceMode};
use flightdeck_ownship::{TelemetryGroup, flight_phase::Sample};
use great_circle::{LatLon, Sphere};
use std::cell::Cell;

thread_local! {
    pub(super) static REPORT_SCANS: Cell<u32> = const { Cell::new(0) };
    pub(super) static AIRPORT_SCANS: Cell<u32> = const { Cell::new(0) };
}

type Test = Result<(), Box<dyn std::error::Error>>;
const UTC: i64 = 1767268800;

fn scans() -> (u32, u32) {
    (REPORT_SCANS.get(), AIRPORT_SCANS.get())
}

fn position(nm: f64) -> LatLon {
    Sphere::EARTH.destination(LatLon::new(40.6925, -74.1687), 90., nm * 1852.)
}

fn ground() -> Result<FlightDeckSession, crate::FlightDeckError> {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    for n in 0..=5 {
        s.flight.update(
            n * 1000,
            Sample {
                speed_kt: Some(0.),
                gps_ft: Some(15.),
                ..Default::default()
            },
        );
    }
    REPORT_SCANS.set(0);
    AIRPORT_SCANS.set(0);
    Ok(s)
}

fn add(s: &mut FlightDeckSession, id: &str, nm: f64, age: i64, now: u64) {
    let p = position(nm);
    s.barometer
        .reports
        .insert(id, (p.lat_deg, p.lon_deg), UTC - age, 30.12, UTC, now);
}

fn frame(s: &mut FlightDeckSession, now: u64, nm: f64) -> Result<String, crate::FlightDeckError> {
    let p = position(nm);
    let own = &mut s.ownship;
    own.gnss_valid = true;
    own.latitude_deg = Some(p.lat_deg);
    own.longitude_deg = Some(p.lon_deg);
    own.ground_speed_kt = Some(0.);
    own.ground_vector_valid = true;
    own.set_geometric_altitude(Some(4.57), now);
    own.clock.mark(TelemetryGroup::Position, now);
    own.clock.mark(TelemetryGroup::GroundVector, now);
    s.barometer.panel = Some((now, 0.));
    s.render_pad_frame(now)?;
    Ok(s.altimetry()
        .and_then(|t| t.station.as_ref())
        .map_or(String::new(), |r| r.id.clone()))
}

#[test]
fn searches_run_once_until_expiry_movement_update_or_five_seconds() -> Test {
    let mut s = ground()?;
    add(&mut s, "KEWR", 0., 5398, 5000);
    for ms in [5000, 5000, 5001, 5010, 6000, 6999] {
        assert_eq!(frame(&mut s, ms, 0.)?, "KEWR");
        assert!(s.altimetry().is_some_and(|t| t.field.is_some()));
    }
    assert_eq!(scans(), (1, 1));
    assert_eq!(frame(&mut s, 7000, 0.)?, "");
    assert_eq!(scans(), (2, 2));
    assert_eq!(frame(&mut s, 7500, 0.19)?, "");
    assert_eq!(scans(), (2, 2));
    frame(&mut s, 7600, 0.21)?;
    assert_eq!(scans(), (3, 3));
    add(&mut s, "KEWR", 0., 1, 7601);
    assert_eq!(frame(&mut s, 7601, 0.21)?, "KEWR");
    assert_eq!(scans(), (4, 4));
    add(&mut s, "KEWR", 0., 1, 7700); // duplicate, no new information
    for ms in [7700, 8700, 9700, 10700, 11700, 12600] {
        frame(&mut s, ms, 0.21)?;
    }
    assert_eq!(scans(), (4, 4));
    frame(&mut s, 12601, 0.21)?;
    assert_eq!(scans(), (5, 5));
    Ok(())
}

#[test]
fn station_handoff_requires_five_nm_unless_expired_or_out_of_range() -> Test {
    let mut s = ground()?;
    add(&mut s, "KEWR", 0., 5398, 5000);
    add(&mut s, "KJFK", 20., 30, 5000);
    for (ms, nm, id) in [
        (5000, 8., "KEWR"),
        (5200, 10.5, "KEWR"),
        (5400, 12.4, "KEWR"),
        (5600, 12.7, "KJFK"),
        (5800, 9., "KJFK"),
        (6100, 7., "KEWR"),
        (7000, 7., "KJFK"),
        (7400, 120.1, ""),
    ] {
        assert_eq!(frame(&mut s, ms, nm)?, id, "{nm} NM");
    }
    let mut s = ground()?;
    add(&mut s, "KEWR", 0., 1, 5000);
    add(&mut s, "KJFK", 2., 1, 5000);
    assert_eq!(frame(&mut s, 5000, 0.)?, "KEWR");
    assert_eq!(frame(&mut s, 6000, 99.95)?, "KEWR");
    assert_eq!(frame(&mut s, 6100, 100.05)?, "KJFK");
    Ok(())
}

#[test]
fn station_offer_and_field_include_metric_pressure() -> Test {
    let mut s = ground()?;
    add(&mut s, "KEWR", 0., 10, 5000);
    frame(&mut s, 5000, 0.)?;
    let status: serde_json::Value = serde_json::from_str(&s.surveillance_and_panel_status_json())?;
    for path in [
        "/altimetry/offer/hpa",
        "/altimetry/station/hpa",
        "/altimetry/field/hpa",
    ] {
        let v = status
            .pointer(path)
            .and_then(serde_json::Value::as_f64)
            .ok_or_else(|| path.to_string())?;
        let expected = if path.contains("field") { 1014. } else { 1020. };
        assert_eq!(v.round(), expected);
    }
    Ok(())
}

#[test]
fn slight_movement_cannot_keep_a_field_beyond_the_lookup_radius() -> Test {
    let mut s = ground()?;
    // Move across the built-in 2 km radius by less than 0.2 NM.
    frame(&mut s, 5000, 1.0)?;
    let field_id = |s: &FlightDeckSession| {
        s.altimetry()
            .and_then(|t| t.field.as_ref())
            .map(|f| f.id.clone())
    };
    assert_eq!(field_id(&s).as_deref(), Some("KEWR"));
    frame(&mut s, 5100, 1.17)?;
    assert_ne!(field_id(&s).as_deref(), Some("KEWR"));
    assert_eq!(scans(), (1, 1));
    Ok(())
}

#[test]
fn handoff_at_exactly_five_nm_and_cache_at_point_two_nm() -> Test {
    let mut s = ground()?;
    add(&mut s, "KEWR", 0., 20, 5000);
    add(&mut s, "KJFK", 20., 10, 5000);
    assert_eq!(frame(&mut s, 5000, 0.)?, "KEWR");
    assert_eq!(frame(&mut s, 5100, 0.2)?, "KEWR");
    assert_eq!(scans(), (1, 1));
    assert_eq!(frame(&mut s, 5200, 12.5)?, "KJFK");
    assert_eq!(frame(&mut s, 5300, 7.5)?, "KEWR");
    Ok(())
}
