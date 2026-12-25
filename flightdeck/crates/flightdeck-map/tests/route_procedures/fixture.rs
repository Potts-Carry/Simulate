//! Procedures of a small world, and the routes that follow them.

use flightdeck_map::cifp::{CifpDatabase, RouteProcedure, RouteProcedureRequest};
use flightdeck_map::flight_plan::{
    AirwayLeg, FlightPlanWaypoint, WaypointAltitudeConstraint, WaypointKind, WaypointTurnDirection,
    WaypointTurnType,
};

pub(crate) const SID: u8 = 0;
pub(crate) const STAR: u8 = 1;
pub(crate) const IAP: u8 = 2;

type Part<'a> = (&'a str, u8, &'a [&'a str]);

/// Airport, name, family and parts. A point without a position starts with `-`, and a leg without a
/// point is `-` alone.
const PROCEDURES: [(&str, &str, u8, &[Part<'static>]); 11] = [
    (
        "KAAA",
        "ALLRW1",
        SID,
        &[
            ("RW04", 0, &["ONE", "TWO", "END"]),
            ("RW22", 0, &["SIX", "TWO", "END"]),
        ],
    ),
    (
        "KAAA",
        "BASIC2",
        SID,
        &[
            ("", 1, &["CLIMB", "MID", "GATE"]),
            ("WEST", 2, &["GATE", "HALF", "WEST"]),
            ("NORTH", 2, &["GATE", "NORTH"]),
        ],
    ),
    ("KAAA", "RADAR3", SID, &[("", 1, &["-"])]),
    (
        "KBBB",
        "ARDEN4",
        STAR,
        &[
            ("EAST", 2, &["EAST", "HALFE", "MEET"]),
            ("SOUTH", 2, &["SOUTH", "MEET"]),
            ("", 1, &["MEET", "DOWN", "LAST"]),
        ],
    ),
    ("KBBB", "ONLYT5", STAR, &[("EAST", 2, &["EAST", "MEET"])]),
    (
        "KBBB",
        "RWYSS6",
        STAR,
        &[
            ("RW01", 0, &["INN", "FORK", "LEFT"]),
            ("RW19", 0, &["INN", "FORK", "RIGHT"]),
        ],
    ),
    ("KCCC", "ARDEN4", STAR, &[("", 1, &["OTHER", "PLACE"])]),
    ("KCCC", "BACK7", SID, &[("", 1, &["AWAY"])]),
    (
        "KDDD",
        "HOLES1",
        SID,
        &[
            ("", 1, &["START", "-LOST", "-LOST", "MID", "-", "GATE"]),
            ("WEST", 2, &["GATE", "-GONE", "WEST"]),
            ("NORTH", 2, &["GATE", "NORTH", "-BEHND"]),
        ],
    ),
    (
        "KDDD",
        "HOLES2",
        STAR,
        &[
            ("OLD", 2, &["-OLD", "-LOST", "MEET"]),
            ("EAST", 2, &["EAST", "MEET"]),
            ("", 1, &["MEET", "DOWN", "-LAST"]),
        ],
    ),
    (
        "KDDD",
        "R36",
        IAP,
        &[
            ("OLD", 2, &["-OLD", "FEED"]),
            ("", 1, &["FEED", "-LOST", "FINAL", "RW36"]),
        ],
    ),
];

#[cfg(test)]
fn pad8(s: &str) -> [u8; 8] {
    let mut out = [0_u8; 8];
    out[..s.len()].copy_from_slice(s.as_bytes());
    out
}

#[cfg(test)]
pub(crate) fn database() -> CifpDatabase {
    let (mut procedures, mut transitions, mut legs) = (Vec::new(), Vec::new(), Vec::new());
    for (airport, name, kind, parts) in PROCEDURES {
        procedures.extend(pad8(airport));
        procedures.extend(pad8(name));
        procedures.extend([kind, b'5']);
        procedures.extend((parts.len() as u16).to_le_bytes());
        procedures.extend((transitions.len() as u32 / 16).to_le_bytes());
        for (ident, phase, points) in parts {
            transitions.extend(pad8(ident));
            transitions.extend([*phase, b'5']);
            transitions.extend((points.len() as u16).to_le_bytes());
            transitions.extend((legs.len() as u32 / 32).to_le_bytes());
            for point in *points {
                legs.extend(pad8(point.trim_start_matches('-')));
                legs.extend(*b"TF");
                legs.extend([3, 1, u8::from(!point.starts_with('-')), 0, 0, 0]);
                legs.extend(40_000_000_i32.to_le_bytes());
                legs.extend((-75_000_000_i32).to_le_bytes());
                legs.extend(9_000_u32.to_le_bytes());
                legs.extend(0_u32.to_le_bytes());
            }
        }
    }
    let mut out = Vec::from(*b"FBCIFP01");
    out.extend(1_u32.to_le_bytes());
    out.extend(*b"2612");
    out.extend([0_u8; 8]);
    out.extend((PROCEDURES.len() as u32).to_le_bytes());
    out.extend((transitions.len() as u32 / 16).to_le_bytes());
    out.extend((legs.len() as u32 / 32).to_le_bytes());
    out.extend([0_u8; 12]);
    out.extend(procedures);
    out.extend(transitions);
    out.extend(legs);
    CifpDatabase::from_bytes(out).unwrap()
}

pub(crate) fn point(ident: &str) -> FlightPlanWaypoint {
    let is_airport = ident.len() == 4 && ident.starts_with('K');
    FlightPlanWaypoint {
        id: String::new(),
        point_key: format!("nav:{ident}"),
        ident: ident.to_owned(),
        kind: if is_airport {
            WaypointKind::Airport
        } else {
            WaypointKind::Fix
        },
        name: String::new(),
        region: String::new(),
        latitude_deg: 40.0,
        longitude_deg: -75.0,
        altitude_datum_m: 0.0,
        runways: Vec::new(),
        airway_or_procedure_tag: String::new(),
        altitude_constraint_tag: String::new(),
        altitude_constraint: WaypointAltitudeConstraint::None,
        turn_type: WaypointTurnType::FlyBy,
        turn_direction: WaypointTurnDirection::Auto,
        procedure_role_tag: String::new(),
        is_missed_approach: false,
        icao_definition: None,
        speed_level_change: None,
        route_modifier: None,
        tot_utc_s: None,
        joins_procedure: false,
        airway_leg: None,
    }
}

/// A point that an airway led to.
pub(crate) fn on_airway(airway: &str, from: &str, ident: &str) -> FlightPlanWaypoint {
    FlightPlanWaypoint {
        point_key: format!("cifp-awy:{airway}:{ident}"),
        airway_or_procedure_tag: airway.to_owned(),
        airway_leg: Some(AirwayLeg {
            airway: airway.to_owned(),
            from: from.to_owned(),
            to: ident.to_owned(),
        }),
        ..point(ident)
    }
}

pub(crate) fn points(text: &str) -> Vec<FlightPlanWaypoint> {
    text.split_whitespace().map(point).collect()
}

pub(crate) fn idents(route: &[FlightPlanWaypoint]) -> String {
    let idents: Vec<&str> = route.iter().map(|w| w.ident.as_str()).collect();
    idents.join(" ")
}

/// Follows the first word of `words` after `before`.
#[cfg(test)]
pub(crate) fn follow(before: &str, words: &str) -> Option<RouteProcedure> {
    let mut words = words.split_whitespace().map(str::to_owned);
    database().follow_route_procedure(&RouteProcedureRequest {
        waypoints: points(before),
        word: words.next().unwrap(),
        next_words: words.collect(),
        ..RouteProcedureRequest::default()
    })
}

#[cfg(test)]
pub(crate) fn followed(before: &str, words: &str) -> (String, usize, Option<String>) {
    let route = follow(before, words).unwrap();
    (
        idents(&route.waypoints),
        route.words_used,
        route.next_point_tag,
    )
}
