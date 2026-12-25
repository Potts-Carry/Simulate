//! Clearances read with the points of a session.

use flightdeck_map::navdata::NavdataCycleWindow;
use flightdeck_ownship::planet::PlanetaryReference;
use icao_fpl::{FiledFlight, RouteData, read_atc_amendment};

use super::ClearanceRouteData;
use crate::session::FlightDeckSession;

const AIRPORT: u8 = 0;
const VORTAC: u8 = 1;
const FIX: u8 = 6;
const VALID_UNTIL: f64 = 1_000.0;

/// A session with navigation data for `points`, valid until [`VALID_UNTIL`].
fn session(planet: PlanetaryReference) -> FlightDeckSession {
    let points = [
        ("BLARE", FIX, 39.4, -75.5),
        ("DQO", VORTAC, 39.7, -75.6),
        ("ENO", VORTAC, 39.2, -75.5),
        ("KDOV", AIRPORT, 39.1, -75.5),
        ("KPNE", AIRPORT, 40.1, -75.0),
    ];
    let (mut table, mut names) = (Vec::new(), Vec::new());
    for (name, kind, lat, lon) in points {
        let mut ident = [0_u8; 8];
        ident[..name.len()].copy_from_slice(name.as_bytes());
        table.extend(ident);
        table.extend([kind, name.len() as u8]);
        table.extend(*b"DE");
        table.extend(((lat * 1e6) as i32).to_le_bytes());
        table.extend(((lon * 1e6) as i32).to_le_bytes());
        table.extend((names.len() as u32).to_le_bytes());
        names.extend(name.bytes());
    }
    let mut pack = Vec::from(*b"SIMWPT01");
    pack.extend(1_u32.to_le_bytes());
    pack.extend((points.len() as u32).to_le_bytes());
    pack.extend(table);
    pack.extend(names);
    let mut session = FlightDeckSession::new_on(planet).unwrap();
    let cycle = NavdataCycleWindow {
        airac_code: "2613".to_owned(),
        effective_date: "2026-12-24".to_owned(),
        effective_from_utc_s: 0.0,
        effective_until_utc_s: VALID_UNTIL,
    };
    assert!(session.load_navdata_simwpt(&pack, cycle));
    session
}

fn earth() -> FlightDeckSession {
    session(PlanetaryReference::earth_wgs84_egm96())
}

/// The route and the unread words of a clearance for a flight from KDOV to `destination`.
fn read(data: &ClearanceRouteData<'_>, destination: &str) -> [String; 2] {
    let flight = FiledFlight {
        departure: Some("KDOV"),
        destination: Some(destination),
        route: "ENO DQO",
        ..FiledFlight::default()
    };
    let text = "VIA ENO BLARE DQO HAVE A GOOD DAY";
    let read = read_atc_amendment(text, &flight, data);
    [read.route_raw, read.unread.join(", ")]
}

#[test]
fn current_points_tell_a_route_from_plain_language() {
    let session = earth();
    let data = ClearanceRouteData::new(Some(&session), None, 1.0);
    assert_eq!(read(&data, "KPNE"), ["ENO BLARE DQO", "HAVE A GOOD DAY"]);
}

#[test]
fn without_current_points_of_the_whole_flight_every_word_stays() {
    let session = earth();
    let every_word = ["ENO BLARE DQO HAVE GOOD DAY", "A"];
    let expired = ClearanceRouteData::new(Some(&session), None, VALID_UNTIL);
    let none = ClearanceRouteData::new(None, None, 1.0);
    for data in [expired, none] {
        assert_eq!(read(&data, "KPNE"), every_word);
    }
    let abroad = ClearanceRouteData::new(Some(&session), None, 1.0);
    assert_eq!(read(&abroad, "EGLL"), every_word);
}

#[test]
fn the_airports_of_the_world_are_names_but_no_coverage() {
    let session = earth();
    let data = ClearanceRouteData::new(Some(&session), None, 1.0);
    assert!(data.has_point("EGLL") && !data.covers("EGLL"));
    assert!(data.has_point("KPNE") && data.covers("KPNE"));
    assert!(data.has_point("DQO") && !data.covers("DQO"));
    assert!(!data.has_point("GOOD") && !data.has_point("LHR"));
}

#[test]
fn another_body_has_no_points_for_a_clearance() {
    let session = session(PlanetaryReference::moon_iau());
    let data = ClearanceRouteData::new(Some(&session), None, 1.0);
    assert!(!data.covers("KDOV") && !data.has_point("ENO"));
}
