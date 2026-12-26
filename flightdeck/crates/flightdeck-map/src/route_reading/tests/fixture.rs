//! A small world with airports, fixes, airways and procedures.

use crate::cifp::CifpDatabase;
use crate::flight_plan::{
    FlightPlanAction, FlightPlanState, FlightPlanWaypoint, format_icao_route, reduce,
};
use crate::navdata::{NavdataCycleWindow, NavdataStore};
use flightdeck_ownship::planet::PlanetaryReference;

use crate::route_reading::{PointIds, RouteReadRequest, RouteReading, RouteSources, RouteText};

const AIRPORT: u8 = 0;
const VORTAC: u8 = 1;
const NDB: u8 = 5;
const FIX: u8 = 6;

/// Points in degrees north and west.
const POINTS: [(&str, u8, f64, f64); 22] = [
    ("BASE", FIX, 39.0, 75.0),
    ("CENTR", FIX, 40.0, 76.4),
    ("CLIMB", FIX, 40.9, 74.2),
    ("EMI", VORTAC, 39.5, 77.0),
    ("ENO", VORTAC, 39.2, 75.5),
    ("ENTER", FIX, 39.4, 75.2),
    ("FAR", FIX, 38.5, 75.0),
    ("FAR", FIX, 20.0, 160.0),
    ("GATE", FIX, 40.8, 74.5),
    ("HERE", FIX, 40.3, 74.9),
    ("J15", AIRPORT, 40.2, 75.8),
    ("KQQA", AIRPORT, 41.0, 74.0),
    ("KQQB", AIRPORT, 39.0, 76.0),
    ("MXE", VORTAC, 39.9, 75.7),
    ("MXE", NDB, 39.95, 75.68),
    ("N51", AIRPORT, 40.6, 74.7),
    ("NORTH", FIX, 41.5, 75.0),
    ("PTW", VORTAC, 40.2, 75.6),
    ("SBJ", VORTAC, 40.6, 74.7),
    ("STAY1", FIX, 40.0, 75.0),
    ("WEST", FIX, 40.7, 76.0),
    ("WIDE", FIX, 40.1, 75.0),
];

/// Airways and their fixes.
pub(super) const AIRWAYS: [(&str, &[&str]); 9] = [
    ("AR11", &["SBJ", "WIDE", "MXE"]),
    ("BR1V", &["MXE", "ENO"]),
    ("J15", &["AWAY", "ALONE"]),
    ("RTE7", &["PTW", "MXE"]),
    ("V29", &["BASE", "MXE", "ENO", "FAR"]),
    ("V3", &["SBJ", "PTW", "MXE", "EMI"]),
    ("V6", &["NORTH", "SBJ", "PTW", "WEST"]),
    ("V8", &["SBJ", "PTW", "CENTR", "MXE", "FAR"]),
    ("ZK6", &["HERE", "MXE"]),
];

/// Airport, name, family and parts of the procedures. Family 0 departs, family 1 arrives. A point
/// without a position starts with `-`, and a leg without a point is `-` alone.
type Part<'a> = (&'a str, u8, &'a [&'a str]);
const PROCEDURES: [(&str, &str, u8, &[Part<'static>]); 5] = [
    (
        "KQQA",
        "GOING2",
        0,
        &[
            ("", 1, &["CLIMB", "GATE"]),
            ("SBJ", 2, &["GATE", "SBJ"]),
            ("NORTH", 2, &["GATE", "NORTH"]),
        ],
    ),
    ("KQQA", "PLAIN1", 0, &[("", 1, &["CLIMB", "SBJ"])]),
    ("KQQA", "RADAR3", 0, &[("", 1, &["-"])]),
    ("KQQA", "HOLED1", 0, &[("", 1, &["CLIMB", "-LOST", "GATE"])]),
    (
        "KQQB",
        "INTO4",
        1,
        &[("ENO", 2, &["ENO", "ENTER"]), ("", 1, &["ENTER", "BASE"])],
    ),
];

fn ident8(name: &str) -> [u8; 8] {
    let mut out = [0_u8; 8];
    for (to, from) in out.iter_mut().zip(name.bytes()) {
        *to = from;
    }
    out
}

fn position(name: &str) -> [u8; 8] {
    let found = POINTS.iter().find(|point| point.0 == name);
    let (lat, lon) = found.map_or((45.0, -100.0), |point| (point.2, -point.3));
    let mut out = [0_u8; 8];
    let (first, second) = out.split_at_mut(4);
    first.copy_from_slice(&((lat * 1e6) as i32).to_le_bytes());
    second.copy_from_slice(&((lon * 1e6) as i32).to_le_bytes());
    out
}

fn navdata() -> NavdataStore {
    let (mut table, mut names) = (Vec::new(), Vec::new());
    for (name, kind, lat, lon) in POINTS {
        table.extend(ident8(name));
        table.extend([kind, name.len() as u8]);
        table.extend(*b"NJ");
        table.extend(((lat * 1e6) as i32).to_le_bytes());
        table.extend(((-lon * 1e6) as i32).to_le_bytes());
        table.extend((names.len() as u32).to_le_bytes());
        names.extend(name.bytes());
    }
    let mut out = Vec::from(*b"SIMWPT01");
    out.extend(1_u32.to_le_bytes());
    out.extend((POINTS.len() as u32).to_le_bytes());
    out.extend(table);
    out.extend(names);
    let mut store = NavdataStore::default();
    let cycle = NavdataCycleWindow {
        airac_code: "2613".to_owned(),
        effective_date: "2026-12-24".to_owned(),
        effective_from_utc_s: 0.0,
        effective_until_utc_s: 1e12,
    };
    assert!(store.load_simwpt(&out, cycle), "the fixture is a pack");
    store
}

pub(super) fn procedures() -> CifpDatabase {
    let (mut airways, mut fixes) = (Vec::new(), Vec::new());
    for (name, points) in AIRWAYS {
        airways.extend(ident8(name));
        airways.extend([0_u8; 2]);
        airways.extend((points.len() as u16).to_le_bytes());
        airways.extend((fixes.len() as u32 / 24).to_le_bytes());
        for point in points {
            fixes.extend(ident8(point));
            fixes.extend(*b"K6");
            fixes.extend([5, 0]);
            fixes.extend(position(point));
            fixes.extend(30_u16.to_le_bytes());
            fixes.extend([0_u8; 2]);
        }
    }
    let (mut table, mut transitions, mut legs) = (Vec::new(), Vec::new(), Vec::new());
    for (airport, name, family, parts) in PROCEDURES {
        table.extend(ident8(airport));
        table.extend(ident8(name));
        table.extend([family, b'5']);
        table.extend((parts.len() as u16).to_le_bytes());
        table.extend((transitions.len() as u32 / 16).to_le_bytes());
        for (ident, phase, points) in parts {
            transitions.extend(ident8(ident));
            transitions.extend([*phase, b'5']);
            transitions.extend((points.len() as u16).to_le_bytes());
            transitions.extend((legs.len() as u32 / 32).to_le_bytes());
            for point in *points {
                let has_position = !point.starts_with('-');
                legs.extend(ident8(point.trim_start_matches('-')));
                legs.extend(*b"TF");
                legs.extend([3, 1, u8::from(has_position), 0, 0, 0]);
                legs.extend(position(point));
                legs.extend([0_u8; 8]);
            }
        }
    }
    let mut out = Vec::from(*b"FBCIFP01");
    out.extend(1_u32.to_le_bytes());
    out.extend(*b"2613");
    for count in [
        AIRWAYS.len(),
        fixes.len() / 24,
        PROCEDURES.len(),
        transitions.len() / 16,
        legs.len() / 32,
    ] {
        out.extend((count as u32).to_le_bytes());
    }
    out.extend([0_u8; 12]);
    for part in [airways, fixes, table, transitions, legs] {
        out.extend(part);
    }
    CifpDatabase::from_bytes(out).unwrap()
}

/// Reads `text` in this world.
pub(super) fn read(text: RouteText) -> RouteReading {
    read_request(&RouteReadRequest {
        text,
        point_ids: PointIds::starting_at("00000000-0000-4000-8000-0000000000FF").unwrap(),
        user_points: Vec::new(),
        near: Some((40.0, -75.0)),
        can_use_navdata: true,
        now_utc_s: 1_000.0,
    })
}

pub(super) fn read_request(request: &RouteReadRequest) -> RouteReading {
    let (navdata, procedures) = (navdata(), procedures());
    RouteSources {
        navdata: &navdata,
        procedures: Some(&procedures),
        planet: PlanetaryReference::earth_wgs84_egm96(),
    }
    .read(request)
}

/// Reads the three fields of a flight plan from `KQQA | SBJ V3 MXE | KQQB`, where `-` is nothing.
pub(super) fn plan(fields: &str) -> RouteReading {
    let fields: Vec<&str> = fields.split('|').map(str::trim).collect();
    let end = |place: usize| (fields[place] != "-").then(|| fields[place].to_owned());
    read(RouteText::FlightPlan {
        departure: end(0),
        route: fields[1].to_owned(),
        destination: end(2),
    })
}

pub(super) fn state_of(reading: RouteReading) -> FlightPlanState {
    FlightPlanState {
        waypoints: reading.waypoints,
        active_waypoint_index: 1,
        destination_runway: None,
        active_departure_procedure: None,
        active_arrival_procedure: None,
        active_approach_procedure: None,
        direct_to_origin: None,
        direct_to_intercept_deg: None,
        sequencing_suspended: false,
        active_hold: None,
        parallel_offset_nm: 0.0,
        unread: reading.unread,
        route_revision: 0,
        body_radius_meters: 6_371_000.0,
    }
}

pub(super) fn edited(state: &FlightPlanState, action: FlightPlanAction) -> FlightPlanState {
    reduce(state.clone(), action).state
}

/// The three fields of the flight plan for a route.
pub(super) fn written(state: &FlightPlanState) -> String {
    let text = format_icao_route(&state.waypoints, None, None, &state.unread);
    let end = |name: Option<String>| name.unwrap_or_else(|| "-".to_owned());
    format!(
        "{} | {} | {}",
        end(text.departure),
        text.route_raw,
        end(text.destination)
    )
}

pub(super) fn idents(route: &[FlightPlanWaypoint]) -> String {
    let idents: Vec<&str> = route.iter().map(|point| point.ident.as_str()).collect();
    idents.join(" ")
}
