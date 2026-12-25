//! What stays of the airways and of the unread words of a route when the route is edited, and what
//! the route then reads as text.

use flightdeck_map::cifp::CifpDatabase;
use flightdeck_map::flight_plan::{
    FlightPlanAction, FlightPlanState, FlightPlanWaypoint, UnreadRoutePart, UnreadRouteText,
    UnreadRouteWord, WaypointAltitudeConstraint, WaypointKind, WaypointTurnDirection,
    WaypointTurnType, format_icao_route, reduce,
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
fn database() -> CifpDatabase {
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

fn point(ident: &str) -> FlightPlanWaypoint {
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
fn plan(text: &str) -> FlightPlanState {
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

/// Departure, route and destination, with `-` for an end that is not known.
fn text(state: &FlightPlanState) -> String {
    let written = format_icao_route(&state.waypoints, None, None, &state.unread);
    let end = |name: Option<String>| name.unwrap_or_else(|| "-".to_owned());
    format!(
        "{} | {} | {}",
        end(written.departure),
        written.route_raw,
        end(written.destination)
    )
}

fn edited(state: &FlightPlanState, action: FlightPlanAction) -> FlightPlanState {
    reduce(state.clone(), action).state
}

#[cfg(test)]
fn without(state: &FlightPlanState, ident: &str) -> FlightPlanState {
    let index = state
        .waypoints
        .iter()
        .position(|w| w.ident == ident)
        .unwrap();
    edited(state, FlightPlanAction::RemoveWaypointAtIndex { index })
}

#[cfg(test)]
fn with(state: &FlightPlanState, ident: &str, index: usize) -> FlightPlanState {
    let waypoint = point(ident);
    edited(
        state,
        FlightPlanAction::InsertWaypointAtIndex { waypoint, index },
    )
}

fn turned(state: &FlightPlanState) -> FlightPlanState {
    edited(state, FlightPlanAction::ReverseRoute)
}

fn badges(state: &FlightPlanState) -> Vec<(&str, &str)> {
    let points = state.waypoints.iter();
    points
        .map(|w| (w.ident.as_str(), w.airway_or_procedure_tag.as_str()))
        .collect()
}

#[test]
fn an_airway_is_written_where_it_leads_from_point_to_point() {
    for (route, written) in [
        ("KAAA SBJ V3 MXE KBBB", "KAAA | SBJ V3 MXE | KBBB"),
        (
            "KAAA SBJ V3 MXE V29 ENO KBBB",
            "KAAA | SBJ V3 MXE V29 ENO | KBBB",
        ),
        ("SBJ V3 MXE", "SBJ | V3 | MXE"),
        ("KAAA SBJ V3 MXE", "KAAA | SBJ V3 | MXE"),
        ("SBJ V3 MXE KBBB", "SBJ | V3 MXE | KBBB"),
        ("KAAA MXE V3 SBJ KBBB", "KAAA | MXE V3 SBJ | KBBB"),
        // The airway leads back to the point where it was joined.
        (
            "KAAA SBJ V3 MXE V3 PTW KBBB",
            "KAAA | SBJ V3 MXE V3 PTW | KBBB",
        ),
    ] {
        assert_eq!(text(&plan(route)), written, "{route}");
    }
}

#[test]
fn a_removed_point_takes_only_its_own_legs_out_of_the_airway() {
    let route = plan("KAAA SBJ V3 EMI KBBB");
    assert_eq!(
        text(&without(&route, "SBJ")),
        "KAAA | PTW V3 EMI | KBBB",
        "entry"
    );
    let middle = without(&route, "MXE");
    assert_eq!(text(&middle), "KAAA | SBJ V3 PTW EMI | KBBB", "middle");
    assert_eq!(
        badges(&middle),
        [
            ("KAAA", ""),
            ("SBJ", ""),
            ("PTW", "V3"),
            ("EMI", ""),
            ("KBBB", "")
        ]
    );
    let end = middle.waypoints.iter().find(|w| w.ident == "EMI").unwrap();
    assert_eq!(end.altitude_constraint_tag, "", "the altitude of the leg");
    assert_eq!(text(&without(&route, "EMI")), "KAAA | SBJ V3 MXE | KBBB");
    assert_eq!(text(&without(&route, "KAAA")), "SBJ | V3 EMI | KBBB");
    assert_eq!(text(&without(&route, "KBBB")), "KAAA | SBJ V3 | EMI");

    let junction = without(&plan("KAAA SBJ V3 MXE V29 ENO KBBB"), "MXE");
    assert_eq!(text(&junction), "KAAA | SBJ V3 PTW ENO | KBBB");
}

#[test]
fn a_new_point_parts_an_airway() {
    let route = plan("KAAA SBJ V3 EMI KBBB");
    assert_eq!(
        text(&with(&route, "HERE", 3)),
        "KAAA | SBJ V3 PTW HERE MXE V3 EMI | KBBB"
    );
    assert_eq!(
        text(&with(&route, "HERE", 2)),
        "KAAA | SBJ HERE PTW V3 EMI | KBBB"
    );
    assert_eq!(
        text(&with(&route, "HERE", 1)),
        "KAAA | HERE SBJ V3 EMI | KBBB"
    );
    assert_eq!(
        text(&with(&route, "HERE", 5)),
        "KAAA | SBJ V3 EMI HERE | KBBB"
    );
}

#[test]
fn a_renamed_point_is_no_longer_on_the_airway() {
    let route = plan("KAAA SBJ V3 MXE KBBB");
    let renamed = edited(
        &route,
        FlightPlanAction::UpdateWaypointMetadata {
            id: route.waypoints[2].id.clone(),
            altitude_constraint: WaypointAltitudeConstraint::None,
            turn_type: WaypointTurnType::FlyBy,
            turn_direction: WaypointTurnDirection::Auto,
            custom_ident: Some("MINE".to_owned()),
            custom_kind: None,
        },
    );
    assert_eq!(text(&renamed), "KAAA | SBJ MINE MXE | KBBB");
}

#[test]
fn a_reversed_route_flies_the_same_airways_back() {
    for (route, back) in [
        (
            "KAAA SBJ V3 MXE V29 ENO KBBB",
            "KBBB | ENO V29 MXE V3 SBJ | KAAA",
        ),
        ("SBJ V3 MXE", "MXE | V3 | SBJ"),
        ("KAAA SBJ V3 MXE HERE KBBB", "KBBB | HERE MXE V3 SBJ | KAAA"),
    ] {
        let route = plan(route);
        assert_eq!(text(&turned(&route)), back);
        assert_eq!(text(&turned(&turned(&route))), text(&route));
    }
    let back = turned(&plan("KAAA SBJ V3 MXE KBBB"));
    assert_eq!(
        badges(&back),
        [
            ("KBBB", ""),
            ("MXE", ""),
            ("PTW", "V3"),
            ("SBJ", "V3"),
            ("KAAA", "")
        ]
    );
}

#[test]
fn a_reversed_route_keeps_nothing_that_belongs_to_one_direction() {
    let mut route = plan("KAAA CLIMB SBJ HERE MXE DOWN KBBB");
    let set = |route: &mut FlightPlanState, index: usize, modifier: &str| {
        route.waypoints[index].route_modifier = Some(modifier.to_owned());
    };
    route.waypoints[1].airway_or_procedure_tag = "SID GO1".to_owned();
    route.waypoints[1].point_key = "cifp:CLIMB".to_owned();
    route.waypoints[5].airway_or_procedure_tag = "STAR IN2".to_owned();
    route.waypoints[2].speed_level_change = Some("N0150A095".to_owned());
    set(&mut route, 3, "DCT VFR");
    set(&mut route, 4, "T");
    assert_eq!(
        text(&route),
        "KAAA | GO1 CLIMB SBJ/N0150A095 DCT HERE VFR MXE T DOWN IN2 | KBBB"
    );
    assert_eq!(text(&turned(&route)), "KBBB | MXE HERE DCT SBJ | KAAA");
}

#[test]
fn the_text_stops_at_its_last_point_only() {
    let mut route = plan("KAAA SBJ MXE KBBB");
    route.waypoints[2].route_modifier = Some("DCT T".to_owned());
    assert_eq!(
        text(&with(&route, "HERE", 1)),
        "KAAA | HERE SBJ DCT MXE T | KBBB"
    );
    assert_eq!(
        text(&with(&route, "HERE", 3)),
        "KAAA | SBJ DCT MXE HERE | KBBB"
    );
}

#[test]
fn a_direct_leg_to_the_destination_is_written() {
    let mut route = plan("KAAA SBJ KBBB");
    route.waypoints[2].route_modifier = Some("DCT".to_owned());
    assert_eq!(text(&route), "KAAA | SBJ DCT | KBBB");
}

#[test]
fn unread_words_stay_in_their_place() {
    let route = plan("KAAA SBJ [UL612] MXE [DCT] [FOO] ENO KBBB");
    assert_eq!(text(&route), "KAAA | SBJ UL612 MXE DCT FOO ENO | KBBB");
    assert_eq!(route.unread.unresolved(), ["UL612", "FOO"]);
    for (state, written) in [
        (
            with(&route, "HERE", 4),
            "KAAA | SBJ UL612 MXE DCT FOO ENO HERE | KBBB",
        ),
        (
            without(&route, "MXE"),
            "KAAA | SBJ UL612 DCT FOO ENO | KBBB",
        ),
        (
            without(&route, "SBJ"),
            "KAAA | UL612 MXE DCT FOO ENO | KBBB",
        ),
        (turned(&route), "KBBB | ENO FOO DCT MXE UL612 SBJ | KAAA"),
        (turned(&turned(&route)), &text(&route)),
    ] {
        assert_eq!(text(&state), written);
        assert_eq!(state.unread.unresolved().len(), 2, "{written}");
    }
}

#[test]
fn an_unread_word_on_an_airway_does_not_hide_the_airway() {
    let mut route = plan("KAAA SBJ V3 MXE KBBB");
    let after = Some(route.waypoints[2].id.clone());
    route.unread.words = vec![UnreadRouteWord {
        text: "FOO".to_owned(),
        after,
    }];
    assert_eq!(text(&route), "KAAA | SBJ V3 PTW FOO V3 MXE | KBBB");
}

#[test]
fn unread_words_at_the_ends_leave_no_departure_or_destination() {
    assert_eq!(text(&plan("[FOO] SBJ KBBB")), "- | FOO SBJ | KBBB");
    assert_eq!(text(&plan("KAAA SBJ [FOO]")), "KAAA | SBJ FOO | -");
    assert_eq!(text(&plan("KAAA")), "KAAA | DCT | -");
    assert_eq!(text(&plan("KAAA [FOO]")), "KAAA | FOO | -");
}

#[test]
fn a_departure_or_destination_without_a_point_stays() {
    let mut route = plan("SBJ MXE");
    route.unread.departure = Some("ZZZZ".to_owned());
    route.unread.destination = Some("KXXX".to_owned());
    assert_eq!(text(&route), "ZZZZ | SBJ MXE | KXXX");
    assert_eq!(route.unread.unresolved(), ["KXXX"]);
    assert_eq!(
        text(&with(&route, "HERE", 0)),
        "ZZZZ | HERE SBJ MXE | KXXX",
        "a fix is no departure"
    );
    assert_eq!(text(&with(&route, "KAAA", 0)), "KAAA | SBJ MXE | KXXX");
    assert_eq!(text(&with(&route, "KBBB", 2)), "ZZZZ | SBJ MXE | KBBB");
    assert_eq!(text(&without(&route, "SBJ")), "ZZZZ | MXE | KXXX");
    assert_eq!(text(&turned(&route)), "KXXX | MXE SBJ | ZZZZ");

    route.unread.departure = Some("AFIL".to_owned());
    assert_eq!(text(&turned(&route)), "KXXX | MXE | SBJ");
}

#[test]
fn an_unread_part_goes_when_the_pilot_takes_it_out() {
    let mut route = plan("SBJ [UL612] MXE [FOO] ENO");
    route.unread.departure = Some("KXXX".to_owned());
    let take = |state: &FlightPlanState, part: UnreadRoutePart| {
        edited(state, FlightPlanAction::RemoveUnreadPart { part })
    };
    let one = take(&route, UnreadRoutePart::Word { index: 0 });
    assert_eq!(text(&one), "KXXX | SBJ MXE FOO | ENO");
    let two = take(&one, UnreadRoutePart::Departure);
    assert_eq!(text(&two), "SBJ | MXE FOO | ENO");
    let nothing = reduce(
        two.clone(),
        FlightPlanAction::RemoveUnreadPart {
            part: UnreadRoutePart::Word { index: 7 },
        },
    );
    assert!(!nothing.mutated);
}

#[test]
fn another_route_has_none_of_the_old_words() {
    let route = plan("KAAA SBJ [FOO] MXE KBBB");
    let set = |waypoints: Vec<FlightPlanWaypoint>, unread: Option<UnreadRouteText>| {
        let action = FlightPlanAction::SetWaypoints {
            waypoints,
            destination_runway: None,
            preferred_active_id: None,
            preferred_active_index: None,
            reset_procedures: true,
            unread,
        };
        edited(&route, action)
    };
    assert!(
        set(vec![point("KCCC"), point("KDDD")], None)
            .unread
            .is_empty()
    );
    assert!(edited(&route, FlightPlanAction::ClearAll).unread.is_empty());
    // Points in another order are the same route.
    let mut moved = route.waypoints.clone();
    moved.swap(1, 2);
    assert_eq!(text(&set(moved, None)), "KAAA | MXE SBJ FOO | KBBB");
    let new = plan("KCCC [BAR] KDDD");
    let read = set(new.waypoints.clone(), Some(new.unread.clone()));
    assert_eq!(text(&read), "KCCC | BAR | KDDD");
}

#[test]
fn a_replaced_point_keeps_the_words_after_it() {
    let route = plan("KAAA SBJ [FOO] MXE KBBB");
    let replaced = edited(
        &route,
        FlightPlanAction::ReplaceWaypoint {
            id: "id-SBJ".to_owned(),
            replacement: point("HERE"),
        },
    );
    assert_eq!(text(&replaced), "KAAA | HERE FOO MXE | KBBB");
}

fn way(airways: &[&str], from: &str, to: &str) -> Option<String> {
    let points = database().follow_airways(airways, from, to)?;
    let idents: Vec<&str> = points.iter().map(|w| w.ident.as_str()).collect();
    Some(idents.join(" "))
}

#[test]
fn airways_that_meet_once_lead_on_from_there() {
    assert_eq!(
        way(&["V3", "V29"], "SBJ", "ENO").as_deref(),
        Some("PTW MXE ENO")
    );
    assert_eq!(
        way(&["V3", "RTE7"], "SBJ", "BAH").as_deref(),
        Some("PTW MXE BAH")
    );
    assert_eq!(way(&["V3", "V29"], "SBJ", "HERE"), None, "not on V29");
    assert_eq!(way(&["V3", "J9"], "SBJ", "SIDE"), None, "they do not meet");
    assert_eq!(way(&["V3"], "SBJ", "BEYND"), None, "V3 has a gap");
}

#[test]
fn airways_that_meet_twice_are_followed_when_every_way_is_the_same() {
    // V6 and V3 share SBJ and PTW, and the way over either is the same.
    assert_eq!(
        way(&["V6", "V3"], "NORTH", "MXE").as_deref(),
        Some("SBJ PTW MXE")
    );
    // V8 leaves V3 at PTW and comes back at MXE by another way.
    assert_eq!(way(&["V3", "V8"], "SBJ", "FAR"), None);
    assert_eq!(
        way(&["V8", "V29"], "SBJ", "ENO").as_deref(),
        Some("PTW CENTR MXE ENO")
    );
}
