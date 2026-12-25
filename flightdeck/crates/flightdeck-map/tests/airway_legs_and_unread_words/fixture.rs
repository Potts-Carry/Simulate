//! Airways, points and routes for the tests.

use flightdeck_map::cifp::CifpDatabase;
use flightdeck_map::flight_plan::{
    FlightPlanState, FlightPlanWaypoint, UnreadRouteText, UnreadRouteWord,
    WaypointAltitudeConstraint, WaypointKind, WaypointTurnDirection, WaypointTurnType,
};

/// Airways and their fixes. A gap in the airway follows a fix that ends with `|`.
const AIRWAYS: [(&str, &[&str]); 6] = [
    ("J9", &["ENTRY", "AWAY", "SIDE"]),
    ("RTE7", &["MXE", "BAH"]),
    ("V29", &["BASE", "MXE", "ENO", "FAR"]),
    ("V3", &["SBJ", "PTW", "MXE", "EMI|", "GAP", "BEYND"]),
    ("V6", &["NORTH", "SBJ", "PTW", "WEST"]),
    ("V8", &["SBJ", "PTW", "CENTR", "MXE", "FAR"]),
];

#[cfg(test)]
pub(super) fn database() -> CifpDatabase {
    let pad = |name: &str| {
        let mut out = [0_u8; 8];
        out[..name.len()].copy_from_slice(name.as_bytes());
        out
    };
    let (mut airways, mut fixes) = (Vec::new(), Vec::new());
    for (name, points) in AIRWAYS {
        airways.extend(pad(name));
        airways.extend([0_u8; 2]);
        airways.extend((points.len() as u16).to_le_bytes());
        airways.extend((fixes.len() as u32 / 24).to_le_bytes());
        for point in points {
            fixes.extend(pad(point.trim_end_matches('|')));
            fixes.extend(*b"K6");
            fixes.extend([5, u8::from(point.ends_with('|'))]);
            fixes.extend(40_000_000_i32.to_le_bytes());
            fixes.extend((-75_000_000_i32).to_le_bytes());
            fixes.extend(30_u16.to_le_bytes());
            fixes.extend([0_u8; 2]);
        }
    }
    let mut out = Vec::from(*b"FBCIFP01");
    out.extend(1_u32.to_le_bytes());
    out.extend(*b"2613");
    out.extend((AIRWAYS.len() as u32).to_le_bytes());
    out.extend((fixes.len() as u32 / 24).to_le_bytes());
    out.extend([0_u8; 24]);
    out.extend(airways);
    out.extend(fixes);
    CifpDatabase::from_bytes(out).unwrap()
}

pub(super) fn point(ident: &str) -> FlightPlanWaypoint {
    let is_airport = ident.len() == 4 && ident.starts_with('K');
    FlightPlanWaypoint {
        id: format!("id-{ident}"),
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

/// A route from words like `KAAA SBJ V3 MXE [FOO] KBBB`, where the words in brackets are unread.
#[cfg(test)]
pub(super) fn plan(text: &str) -> FlightPlanState {
    let mut waypoints: Vec<FlightPlanWaypoint> = Vec::new();
    let mut unread = UnreadRouteText::default();
    let mut words = text.split_whitespace().peekable();
    while let Some(word) = words.next() {
        if let Some(name) = word.strip_prefix('[').and_then(|w| w.strip_suffix(']')) {
            unread.words.push(UnreadRouteWord {
                text: name.to_owned(),
                after: waypoints.last().map(|w| w.id.clone()),
            });
        } else if database().lookup_airway(word).is_some() {
            let entry = waypoints.last().unwrap().ident.clone();
            let exit = words.next().unwrap();
            let legs = database().follow_airways(&[word], &entry, exit).unwrap();
            for mut leg in legs {
                leg.id = format!("id-{}-{}", leg.ident, waypoints.len());
                waypoints.push(leg);
            }
        } else {
            waypoints.push(point(word));
        }
    }
    FlightPlanState {
        waypoints,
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
        unread,
        route_revision: 0,
        body_radius_meters: 6_371_000.0,
    }
}
