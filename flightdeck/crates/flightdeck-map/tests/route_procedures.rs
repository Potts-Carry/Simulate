//! Departures and arrivals named in route text: `flightdeck_map::cifp::CifpDatabase::follow_route_procedure`
//! and the way back to text.

use flightdeck_map::cifp::{
    CifpDatabase, RouteProcedure, RouteProcedureRequest, SpliceProcedureRequest,
    splice_procedure_waypoints,
};
use flightdeck_map::flight_plan::{
    AirwayLeg, FlightPlanAction, FlightPlanState, FlightPlanWaypoint, UnreadRouteText,
    WaypointAltitudeConstraint, WaypointKind, WaypointTurnDirection, WaypointTurnType,
    format_icao_route, reduce,
};

const SID: u8 = 0;
const STAR: u8 = 1;

type Part<'a> = (&'a str, u8, &'a [&'a str]);

/// Airport, name, family and parts. A point without a position starts with `-`.
const PROCEDURES: [(&str, &str, u8, &[Part<'static>]); 8] = [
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
    ("KAAA", "RADAR3", SID, &[("", 1, &["-VECT"])]),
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
];

#[cfg(test)]
fn pad8(s: &str) -> [u8; 8] {
    let mut out = [0_u8; 8];
    out[..s.len()].copy_from_slice(s.as_bytes());
    out
}

#[cfg(test)]
fn database() -> CifpDatabase {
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

fn point(ident: &str) -> FlightPlanWaypoint {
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
fn on_airway(airway: &str, from: &str, ident: &str) -> FlightPlanWaypoint {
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

fn points(text: &str) -> Vec<FlightPlanWaypoint> {
    text.split_whitespace().map(point).collect()
}

fn idents(route: &[FlightPlanWaypoint]) -> String {
    let idents: Vec<&str> = route.iter().map(|w| w.ident.as_str()).collect();
    idents.join(" ")
}

/// Follows the first word of `words` after `before`.
#[cfg(test)]
fn follow(before: &str, words: &str) -> Option<RouteProcedure> {
    let mut words = words.split_whitespace().map(str::to_owned);
    database().follow_route_procedure(&RouteProcedureRequest {
        waypoints: points(before),
        word: words.next().unwrap(),
        next_words: words.collect(),
        ..RouteProcedureRequest::default()
    })
}

#[cfg(test)]
fn followed(before: &str, words: &str) -> (String, usize, Option<String>) {
    let route = follow(before, words).unwrap();
    (
        idents(&route.waypoints),
        route.words_used,
        route.next_point_tag,
    )
}

#[test]
fn a_departure_ends_at_the_next_point_of_the_route() {
    for (words, route, words_used) in [
        ("BASIC2 WEST V3 KBBB", "KAAA CLIMB MID GATE HALF WEST", 1),
        (
            "BASIC2 WEST/N0250F190 V3",
            "KAAA CLIMB MID GATE HALF WEST",
            1,
        ),
        (
            "BASIC2 C/WEST/M080F290F350",
            "KAAA CLIMB MID GATE HALF WEST",
            1,
        ),
        ("BASIC2 DCT NORTH", "KAAA CLIMB MID GATE NORTH", 2),
        ("BASIC2 GATE DCT WEST", "KAAA CLIMB MID GATE", 1),
        ("BASIC2 MID KBBB", "KAAA CLIMB MID", 1),
        ("BASIC2 HALF KBBB", "KAAA CLIMB MID GATE HALF", 1),
    ] {
        assert_eq!(
            followed("KAAA", words),
            (route.to_owned(), words_used, None),
            "{words}"
        );
    }
}

#[test]
fn radar_vectors_lead_from_a_departure_to_the_next_point() {
    let tag = |name: &str| Some(format!("SID {name}"));
    assert_eq!(
        followed("KAAA", "RADAR3 WEST KBBB"),
        ("KAAA".to_owned(), 0, tag("RADAR3"))
    );
    assert_eq!(
        followed("KAAA", "BASIC2 ELSE KBBB"),
        ("KAAA CLIMB MID GATE".to_owned(), 0, tag("BASIC2"))
    );
}

#[test]
fn a_departure_waits_for_the_point_where_it_ends() {
    assert_eq!(follow("KAAA", "BASIC2"), None);
    assert_eq!(follow("KAAA", "RADAR3"), None);
    assert_eq!(followed("KAAA", "ALLRW1").0, "KAAA TWO END");
}

#[test]
fn radar_vectors_lead_to_the_next_point_of_a_complete_route() {
    for (word, idents_after) in [
        ("RADAR3", "KAAA WEST KBBB"),
        ("BASIC2", "KAAA CLIMB MID GATE ELSE KBBB"),
    ] {
        let next = if word == "RADAR3" { "WEST" } else { "ELSE" };
        let route = follow(&format!("KAAA {next} KBBB"), word)
            .unwrap()
            .waypoints;
        assert_eq!(idents(&route), idents_after);
        let point = route.iter().find(|w| w.ident == next).unwrap();
        assert_eq!(point.airway_or_procedure_tag, format!("SID {word}"));
        assert!(point.joins_procedure);
    }
    // Nothing on the way to the airport could show the departure.
    assert_eq!(follow("KAAA KBBB", "RADAR3"), None);
}

#[test]
fn an_arrival_begins_at_the_point_before_it() {
    for (before, route) in [
        ("KAAA EAST", "KAAA EAST HALFE MEET DOWN LAST"),
        ("KAAA SOUTH", "KAAA SOUTH MEET DOWN LAST"),
        ("KAAA HALFE", "KAAA HALFE MEET DOWN LAST"),
        ("KAAA MEET", "KAAA MEET DOWN LAST"),
        ("KAAA DOWN", "KAAA DOWN LAST"),
        ("KAAA ELSE", "KAAA ELSE MEET DOWN LAST"),
        ("KAAA", "KAAA MEET DOWN LAST"),
        ("KAAA KDDD EAST", "KAAA KDDD EAST HALFE MEET DOWN LAST"),
    ] {
        assert_eq!(
            followed(before, "ARDEN4 KBBB"),
            (route.to_owned(), 0, None),
            "{before}"
        );
    }
    let entry = &follow("KAAA EAST", "ARDEN4 KBBB").unwrap().waypoints[1];
    assert_eq!(entry.airway_or_procedure_tag, "STAR ARDEN4");
    assert_eq!(
        entry.altitude_constraint,
        WaypointAltitudeConstraint::At { feet: 9_000 }
    );
}

#[test]
fn a_procedure_that_only_differs_by_runway_flies_what_all_runways_share() {
    assert_eq!(followed("KAAA", "ALLRW1 END").0, "KAAA TWO END");
    assert_eq!(followed("KAAA INN", "RWYSS6 KBBB").0, "KAAA INN FORK");
    assert_eq!(followed("KAAA FORK", "RWYSS6 KBBB").0, "KAAA FORK");
}

#[test]
fn a_procedure_belongs_to_the_airports_of_the_flight() {
    assert_eq!(followed("KAAA", "ARDEN4 KCCC").0, "KAAA OTHER PLACE");
    // KCCC is the destination, and KBBB is only flown over.
    assert_eq!(followed("KAAA", "ARDEN4 KBBB KCCC").0, "KAAA OTHER PLACE");
    for (before, words) in [
        ("KAAA EAST", "ARDEN4 KAAA"),
        ("KAAA EAST", "ARDEN4"),
        ("KBBB", "BASIC2 WEST"),
        ("EAST", "BASIC2 WEST"),
        ("KAAA", "ONLYT5 KBBB"),
        ("KAAA", "WEST KBBB"),
    ] {
        assert_eq!(follow(before, words), None, "{before} {words}");
    }

    let hinted = |word: &str, departure: Option<&str>, destination: Option<&str>| {
        database().follow_route_procedure(&RouteProcedureRequest {
            waypoints: points("EAST"),
            word: word.to_owned(),
            departure: departure.map(str::to_owned),
            destination: destination.map(str::to_owned),
            next_words: Vec::new(),
        })
    };
    let arrival = hinted("arden4", None, Some("KBBB")).unwrap();
    assert_eq!(idents(&arrival.waypoints), "EAST HALFE MEET DOWN LAST");
    assert_eq!(arrival.title, "STAR ARDEN4");
    let departure = hinted("BACK7", Some("KCCC"), None).unwrap();
    assert_eq!(idents(&departure.waypoints), "AWAY EAST");
}

#[test]
fn a_procedure_can_be_added_to_a_complete_route() {
    assert_eq!(
        followed("KAAA WEST KBBB", "BASIC2"),
        ("KAAA CLIMB MID GATE HALF WEST KBBB".to_owned(), 0, None)
    );
    assert_eq!(
        followed("KAAA WEST EAST KBBB", "ARDEN4").0,
        "KAAA WEST EAST HALFE MEET DOWN LAST KBBB"
    );
}

#[test]
fn another_procedure_replaces_the_first_and_leaves_the_points_of_the_route() {
    let db = database();
    let route = follow("KAAA SOUTH KBBB", "ARDEN4").unwrap().waypoints;
    assert_eq!(idents(&route), "KAAA SOUTH MEET DOWN LAST KBBB");
    let route = db
        .follow_route_procedure(&RouteProcedureRequest {
            waypoints: route,
            word: "RWYSS6".to_owned(),
            ..RouteProcedureRequest::default()
        })
        .unwrap()
        .waypoints;
    assert_eq!(idents(&route), "KAAA SOUTH INN FORK KBBB");
    assert_eq!(route[1].airway_or_procedure_tag, "");
}

#[test]
fn a_procedure_takes_its_points_along_and_leaves_those_of_the_route() {
    let mut state = FlightPlanState {
        waypoints: points("KAAA CLIMB WEST HALFE MEET KBBB"),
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
        unread: UnreadRouteText::default(),
        route_revision: 0,
        body_radius_meters: 6_371_000.0,
    };
    // As read from a panel, which does not say which points the route has of its own.
    for (i, tag) in [(1, "SID A1"), (2, "SID A1"), (3, "STAR B2"), (4, "STAR B2")] {
        state.waypoints[i].airway_or_procedure_tag = tag.to_owned();
    }
    let cleared = |state: &FlightPlanState, proc_kind: u8| {
        let clear = FlightPlanAction::ClearProcedure { proc_kind };
        idents(&reduce(state.clone(), clear).state.waypoints)
    };
    assert_eq!(cleared(&state, SID), "KAAA HALFE MEET KBBB");
    assert_eq!(cleared(&state, STAR), "KAAA CLIMB WEST KBBB");

    state.waypoints[2].joins_procedure = true;
    state.waypoints[3].joins_procedure = true;
    assert_eq!(cleared(&state, SID), "KAAA WEST HALFE MEET KBBB");
    assert_eq!(cleared(&state, STAR), "KAAA CLIMB WEST HALFE KBBB");
}

#[test]
fn a_procedure_of_a_saved_plan_joins_where_the_route_text_says() {
    let route = follow("KAAA HALFE KBBB", "ARDEN4").unwrap().waypoints;
    let all_legs = follow("KAAA EAST KBBB", "ARDEN4").unwrap().waypoints[1..6].to_vec();
    let restored = |keeps_ends: bool| {
        let result = splice_procedure_waypoints(&SpliceProcedureRequest {
            current_waypoints: route.clone(),
            kind: STAR,
            airport_ident: "KBBB".to_owned(),
            short_badge: "STAR ARDEN4".to_owned(),
            associated_runway_designator: None,
            raw_legs: all_legs.clone(),
            airport_waypoint: None,
            keeps_ends,
        });
        idents(&result.waypoints)
    };
    assert_eq!(restored(true), "KAAA HALFE MEET DOWN LAST KBBB");
    // The pilot has just chosen the transition, so all of it is flown.
    assert_eq!(restored(false), "KAAA EAST HALFE MEET DOWN LAST KBBB");
}

fn text(route: &[FlightPlanWaypoint]) -> String {
    format_icao_route(route, None, None, &UnreadRouteText::default()).route_raw
}

#[cfg(test)]
fn star_after(mut route: Vec<FlightPlanWaypoint>) -> Vec<FlightPlanWaypoint> {
    route = database()
        .follow_route_procedure(&RouteProcedureRequest {
            waypoints: route,
            word: "ARDEN4".to_owned(),
            next_words: vec!["KBBB".to_owned()],
            ..RouteProcedureRequest::default()
        })
        .unwrap()
        .waypoints;
    route.push(point("KBBB"));
    route
}

#[test]
fn procedures_are_written_back_as_they_were_entered() {
    let mut route = follow("KAAA", "BASIC2 WEST").unwrap().waypoints;
    route.extend([
        on_airway("V3", "WEST", "PTW"),
        on_airway("V3", "PTW", "EAST"),
    ]);
    assert_eq!(text(&star_after(route)), "BASIC2 WEST V3 EAST ARDEN4");

    let one_leg = vec![point("KAAA"), point("SBJ"), on_airway("V3", "SBJ", "HALFE")];
    assert_eq!(text(&star_after(one_leg)), "SBJ V3 HALFE ARDEN4");

    let two_airways = vec![
        point("KAAA"),
        point("SBJ"),
        on_airway("V3", "SBJ", "PTW"),
        on_airway("J8", "PTW", "MEET"),
    ];
    assert_eq!(text(&star_after(two_airways)), "SBJ V3 PTW J8 MEET ARDEN4");

    let mut entry = point("EAST");
    entry.speed_level_change = Some("N0250F190".to_owned());
    let route = star_after(vec![point("KAAA"), entry]);
    assert_eq!(text(&route), "EAST/N0250F190 ARDEN4");
}

#[test]
fn a_change_along_an_airway_is_kept() {
    let mut middle = on_airway("V3", "SBJ", "PTW");
    middle.speed_level_change = Some("N0150A095".to_owned());
    let mut rules = on_airway("V3", "PTW", "MXE");
    rules.route_modifier = Some("VFR".to_owned());
    let route = [
        point("KAAA"),
        point("SBJ"),
        middle,
        rules,
        on_airway("V3", "MXE", "EMI"),
        point("KBBB"),
    ];
    assert_eq!(text(&route), "SBJ V3 PTW/N0150A095 V3 MXE VFR V3 EMI");
}

#[test]
fn a_change_of_rules_stands_after_the_point_where_it_starts() {
    let mut departure = point("KAAA");
    departure.route_modifier = Some("VFR".to_owned());
    let mut first = point("SBJ");
    first.route_modifier = Some("DCT IFR STAY1/0030".to_owned());
    let route = [departure, first, point("MXE"), point("KBBB")];
    assert_eq!(text(&route), "VFR DCT SBJ IFR STAY1/0030 MXE");
}
