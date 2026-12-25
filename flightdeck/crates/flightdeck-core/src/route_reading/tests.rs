//! What route text is read as, and that the text written for a route reads as that route again.

mod fixture;
mod whole_routes;

use flightdeck_map::flight_plan::{
    FlightPlanAction, FlightPlanState, FlightPlanWaypoint, WaypointAltitudeConstraint, WaypointKind,
};
use flightdeck_map::navdata::search::UserPoint;

use super::{PointIds, RouteReadRequest, RouteText};
use fixture::{AIRWAYS, edited, idents, plan, procedures, read, read_request, state_of, written};

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

fn pasted(text: &str) -> super::RouteReading {
    read(RouteText::Pasted { words: words(text) })
}

fn typed(route: &str, place: usize, text: &str) -> super::RouteReading {
    let route = pasted(route).waypoints;
    read(RouteText::Typed {
        words: words(text),
        route,
        place,
        departure: None,
    })
}

#[test]
fn a_flight_plan_reads_as_the_points_it_passes() {
    for (text, points) in [
        ("KQQA | SBJ V3 MXE | KQQB", "KQQA SBJ PTW MXE KQQB"),
        (
            "KQQA | SBJ V3 MXE V29 ENO | KQQB",
            "KQQA SBJ PTW MXE ENO KQQB",
        ),
        ("KQQA | DCT | KQQB", "KQQA KQQB"),
        ("KQQA | DCT | KQQA", "KQQA KQQA"),
        ("KQQA | SBJ DCT MXE DCT | KQQB", "KQQA SBJ MXE KQQB"),
        (
            "KQQA | GOING2 SBJ V3 MXE | KQQB",
            "KQQA CLIMB GATE SBJ PTW MXE KQQB",
        ),
        (
            "KQQA | MXE V29 ENO INTO4 | KQQB",
            "KQQA MXE ENO ENTER BASE KQQB",
        ),
        ("KQQA | RADAR3 SBJ | KQQB", "KQQA SBJ KQQB"),
        ("KQQA | SBJ N51 | KQQB", "KQQA SBJ N51 KQQB"),
        (
            "KQQA | 4030N07500W SBJ180020 | KQQB",
            "KQQA 4030N07500W SBJ180020 KQQB",
        ),
        ("KQQA | SBJ STAY1/0030 SBJ | KQQB", "KQQA SBJ SBJ KQQB"),
        ("KQQA | SBJ T | KQQB", "KQQA SBJ KQQB"),
        // Military and charted routes with names of other forms.
        ("KQQA | SBJ AR11 MXE | KQQB", "KQQA SBJ WIDE MXE KQQB"),
        (
            "KQQA | HERE ZK6 MXE BR1V ENO | KQQB",
            "KQQA HERE MXE ENO KQQB",
        ),
        ("KQQA | PTW RTE7 MXE | KQQB", "KQQA PTW MXE KQQB"),
        // An airport has the name of an airway that is somewhere else.
        ("KQQA | SBJ J15 MXE | KQQB", "KQQA SBJ J15 MXE KQQB"),
    ] {
        let reading = plan(text);
        assert_eq!(idents(&reading.waypoints), points, "{text}");
        assert!(reading.unread.is_empty(), "{text}: {:?}", reading.unread);
        assert_eq!(written(&state_of(reading)), text);
    }
}

#[test]
fn the_end_of_a_departure_is_written_when_the_text_left_it_out() {
    for (text, points, again) in [
        (
            "KQQA | PLAIN1 V3 MXE | KQQB",
            "KQQA CLIMB SBJ PTW MXE KQQB",
            "KQQA | PLAIN1 SBJ V3 MXE | KQQB",
        ),
        (
            "KQQA | GOING2 FOO MXE | KQQB",
            "KQQA CLIMB GATE MXE KQQB",
            "KQQA | GOING2 GATE FOO MXE | KQQB",
        ),
    ] {
        let reading = plan(text);
        assert_eq!(idents(&reading.waypoints), points);
        assert_eq!(written(&state_of(reading)), again);
        assert_reads_back(&state_of(plan(again)), again);
    }
}

#[test]
fn a_change_stands_at_its_point() {
    let text = "KQQA | SBJ/N0150A095 V3 PTW/M082F350 VFR V3 MXE IFR C/ENO/M082F290F350 | KQQB";
    let reading = plan(text);
    let changes: Vec<_> = reading
        .waypoints
        .iter()
        .map(|w| (w.speed_level_change.as_deref(), w.route_modifier.as_deref()))
        .collect();
    assert_eq!(
        changes,
        [
            (None, None),
            (Some("N0150A095"), None),
            (Some("M082F350"), Some("VFR")),
            (None, Some("IFR")),
            (Some("C/M082F290F350"), None),
            (None, None),
        ]
    );
    assert_eq!(written(&state_of(reading)), text);
}

#[test]
fn a_word_that_does_not_fit_stays_where_it_is() {
    for (text, points, unresolved) in [
        (
            "KQQA | SBJ UL612 MXE ENO | KQQB",
            "KQQA SBJ MXE ENO KQQB",
            "UL612",
        ),
        ("KQQA | SBJ V29 PTW | KQQB", "KQQA SBJ PTW KQQB", "V29"),
        (
            "KQQA | SBJ V3 MXE/D0+30 ENO | KQQB",
            "KQQA SBJ ENO KQQB",
            "V3 MXE/D0+30",
        ),
        ("KQQA | SBJ V3 | KQQB", "KQQA SBJ KQQB", "V3"),
        ("KQQA | V3 MXE | KQQB", "KQQA MXE KQQB", "V3"),
        (
            "KQQA | SBJ FOO V3 MXE | KQQB",
            "KQQA SBJ MXE KQQB",
            "FOO V3",
        ),
        // They meet at two points with another way between them.
        ("KQQA | SBJ V3 V8 FAR | KQQB", "KQQA SBJ FAR KQQB", "V3 V8"),
        (
            "KQQA | GOING2 V6 WEST | KQQB",
            "KQQA WEST KQQB",
            "GOING2 V6",
        ),
        ("KQQA | GOING2 | KQQB", "KQQA KQQB", "GOING2"),
        ("KQQA | RADAR3 | KQQB", "KQQA KQQB", "RADAR3"),
        (
            "KQQA | RADAR3 FOO SBJ | KQQB",
            "KQQA SBJ KQQB",
            "RADAR3 FOO",
        ),
        (
            "KQQA | SBJ GOING2 MXE | KQQB",
            "KQQA SBJ MXE KQQB",
            "GOING2",
        ),
        (
            "KQQA | SBJ DCT FOO DCT MXE | KQQB",
            "KQQA SBJ MXE KQQB",
            "FOO",
        ),
        (
            "KQQA | SBJ FOO STAY1/0030 MXE | KQQB",
            "KQQA SBJ MXE KQQB",
            "FOO",
        ),
        ("KQQA | SBJ T MXE | KQQB", "KQQA SBJ MXE KQQB", ""),
        ("KQQA | FOO IFR SBJ | KQQB", "KQQA SBJ KQQB", "FOO"),
        ("ZZZZ | SBJ MXE DCT | ZZZZ", "SBJ MXE", ""),
        ("AFIL | SBJ | KQQB", "SBJ KQQB", ""),
        ("KXXY | SBJ | KXXZ", "SBJ", "KXXY KXXZ"),
        (
            "KQQA | SBJ 13TDE180020 MXE | KQQB",
            "KQQA SBJ MXE KQQB",
            "13TDE180020",
        ),
        (
            "KQQA | SBJ/N0150A095 V3/N0150A095 MXE | KQQB",
            "KQQA SBJ MXE KQQB",
            "V3/N0150A095",
        ),
    ] {
        let reading = plan(text);
        assert_eq!(idents(&reading.waypoints), points, "{text}");
        assert_eq!(reading.unresolved.join(" "), unresolved, "{text}");
        assert_eq!(written(&state_of(reading)), text);
    }
}

#[test]
fn a_flight_plan_has_published_designators_only() {
    // Airline codes, codes without their first letter, and parts of words.
    for word in ["LHR", "SID", "HAS", "EWR", "TEBX", "SBJ+"] {
        let text = format!("KQQA | SBJ {word} MXE | KQQB");
        let reading = plan(&text);
        assert_eq!(idents(&reading.waypoints), "KQQA SBJ MXE KQQB", "{word}");
        assert_eq!(reading.unresolved, [word]);
    }
    assert_eq!(idents(&plan("KEWR | DCT | EGLL").waypoints), "KEWR EGLL");
    let ends = plan("EWR | SBJ | LHR");
    assert_eq!(ends.unread.departure.as_deref(), Some("EWR"));
    assert_eq!(ends.unread.destination.as_deref(), Some("LHR"));
    // A pilot means the airport.
    let typing = typed("KQQA", 1, "LHR EWR TEB");
    assert_eq!(idents(&typing.waypoints), "KQQA EGLL KEWR KTEB");
    let airport = &typing.waypoints[2];
    assert_eq!(
        (airport.point_key.as_str(), airport.kind),
        ("apt:KEWR", WaypointKind::Airport)
    );
    assert!(!airport.runways.is_empty());
}

#[test]
fn the_nearest_of_several_points_counts() {
    for (text, longitude) in [
        ("KQQA | MXE FAR | KQQB", -75.0),
        ("KQQA | 21N161W FAR | KQQB", -160.0),
        ("ZZZZ | FAR MXE | 21N161W", -160.0),
    ] {
        let route = plan(text).waypoints;
        let far = route.iter().find(|point| point.ident == "FAR").unwrap();
        assert_eq!((far.ident.as_str(), far.longitude_deg), ("FAR", longitude));
    }
}

#[test]
fn a_beacon_does_not_hide_the_vor_of_its_place() {
    // The beacon is nearer to the point before.
    let mxe = &plan("KQQA | SBJ MXE | KQQB").waypoints[2];
    assert_eq!(
        (mxe.ident.as_str(), mxe.kind),
        ("MXE", WaypointKind::Vortac)
    );
}

#[test]
fn a_pasted_route_has_its_aerodromes_at_its_ends() {
    for (text, fields) in [
        ("KQQA SBJ V3 MXE KQQB", "KQQA | SBJ V3 MXE | KQQB"),
        ("N0110A045 KQQA SBJ KQQB", "KQQA | SBJ | KQQB"),
        ("KQQA DCT KQQB", "KQQA | DCT | KQQB"),
        ("KQQA SBJ KQQB/0130", "KQQA | SBJ | KQQB"),
        ("KXXY SBJ.V3.MXE KXXZ", "KXXY | SBJ V3 MXE | KXXZ"),
        ("KQQA FOO KQQB", "KQQA | FOO | KQQB"),
        ("SBJ V3 MXE", "SBJ | V3 | MXE"),
        ("KQQA SBJ V3", "KQQA | SBJ V3 | -"),
        ("KQQA SBJ INTO4", "KQQA | SBJ INTO4 | -"),
        ("KQQA SBJ FOOOO", "KQQA | SBJ FOOOO | -"),
        ("KQQA", "KQQA | DCT | -"),
    ] {
        assert_eq!(written(&state_of(pasted(text))), fields, "{text}");
    }
}

#[test]
fn typed_words_go_into_the_route_at_their_place() {
    for (route, place, text, points, unresolved) in [
        ("KQQA KQQB", 1, "SBJ V3 MXE", "KQQA SBJ PTW MXE KQQB", ""),
        ("KQQA SBJ KQQB", 2, "V3", "KQQA SBJ KQQB", "V3"),
        (
            "KQQA SBJ KQQB",
            2,
            "V3 V29 ENO",
            "KQQA SBJ PTW MXE ENO KQQB",
            "",
        ),
        (
            "KQQA SBJ KQQB",
            2,
            "V3 V8 FAR",
            "KQQA SBJ FAR KQQB",
            "V3 V8",
        ),
        (
            "KQQA SBJ MXE KQQB",
            2,
            "V3 MXE",
            "KQQA SBJ PTW MXE KQQB",
            "",
        ),
        ("KQQA SBJ KQQB", 1, "GOING2", "KQQA CLIMB GATE SBJ KQQB", ""),
        ("KQQA SBJ KQQB", 3, "GOING2", "KQQA CLIMB GATE SBJ KQQB", ""),
        ("KQQA ENO KQQB", 1, "INTO4", "KQQA ENO ENTER BASE KQQB", ""),
        ("KQQA SBJ KQQB", 2, "FOO MXE", "KQQA SBJ MXE KQQB", "FOO"),
        ("KQQA SBJ KQQB", 2, "SBJ", "KQQA SBJ KQQB", ""),
        ("KQQA KQQB", 9, "SBJ", "KQQA KQQB SBJ", ""),
    ] {
        let reading = typed(route, place, text);
        assert_eq!(idents(&reading.waypoints), points, "{text} into {route}");
        assert_eq!(
            reading.unresolved.join(" "),
            unresolved,
            "{text} into {route}"
        );
        assert!(reading.unread.is_empty());
    }
    let met = typed("KQQA SBJ MXE KQQB", 2, "V3 MXE");
    assert_eq!(written(&state_of(met)), "KQQA | SBJ V3 MXE | KQQB");
}

#[test]
fn a_typed_altitude_is_kept() {
    let reading = typed("KQQA KQQB", 1, "SBJ@5000 V3 MXE@6000+ PTW@HIGH");
    let altitudes: Vec<_> = reading
        .waypoints
        .iter()
        .map(|w| w.altitude_constraint)
        .collect();
    assert_eq!(
        altitudes,
        [
            WaypointAltitudeConstraint::None,
            WaypointAltitudeConstraint::At { feet: 5_000 },
            WaypointAltitudeConstraint::None,
            WaypointAltitudeConstraint::AtOrAbove { feet: 6_000 },
            WaypointAltitudeConstraint::None,
        ]
    );
    assert_eq!(reading.unresolved, ["PTW@HIGH"]);
}

#[test]
fn a_picked_point_goes_along_the_words_before_it() {
    let route = pasted("KQQA SBJ KQQB").waypoints;
    let pick = |ident: &str, text: &str| {
        let point = plan(&format!("KQQA | {ident} | KQQB")).waypoints[1].clone();
        read(RouteText::Picked {
            point: Box::new(point),
            words: words(text),
            route: route.clone(),
            place: 2,
        })
    };
    assert_eq!(
        idents(&pick("MXE", "V3").waypoints),
        "KQQA SBJ PTW MXE KQQB"
    );
    let alone = pick("ENO", "V3");
    assert_eq!(idents(&alone.waypoints), "KQQA SBJ ENO KQQB");
    assert_eq!(alone.unresolved, ["V3"]);
}

#[test]
fn a_saved_point_does_not_hide_a_published_one_in_a_flight_plan() {
    let saved = |ident: &str| UserPoint {
        key: format!("usr:earth:{ident}"),
        ident: ident.to_owned(),
        name: "Mine".to_owned(),
        latitude_deg: 45.5,
        longitude_deg: -80.5,
        altitude_datum_m: 0.0,
    };
    let read_as = |text: RouteText| {
        read_request(&RouteReadRequest {
            text,
            point_ids: PointIds::starting_at("00000000-0000-4000-8000-000000000000").unwrap(),
            user_points: vec![saved("SBJ"), saved("FARM")],
            near: None,
            can_use_navdata: true,
            now_utc_s: 1_000.0,
        })
    };
    let names = |reading: super::RouteReading| -> Vec<String> {
        reading.waypoints.into_iter().map(|w| w.name).collect()
    };
    let text = words("SBJ FARM");
    let pasted = read_as(RouteText::Pasted {
        words: text.clone(),
    });
    assert_eq!(names(pasted), ["SBJ", "Mine"]);
    let typed = read_as(RouteText::Typed {
        words: text,
        route: Vec::new(),
        place: 0,
        departure: None,
    });
    assert_eq!(names(typed), ["Mine", "Mine"]);
}

#[test]
fn without_navigation_data_only_positions_are_read() {
    let reading = read_request(&RouteReadRequest {
        text: RouteText::Pasted {
            words: words("KEWR 4030N07500W SBJ180020 SBJ"),
        },
        point_ids: PointIds::starting_at("00000000-0000-4000-8000-000000000000").unwrap(),
        user_points: Vec::new(),
        near: None,
        can_use_navdata: false,
        now_utc_s: 1_000.0,
    });
    assert_eq!(idents(&reading.waypoints), "4030N07500W");
    assert_eq!(reading.unresolved, ["KEWR", "SBJ180020", "SBJ"]);
}

#[test]
fn every_point_gets_an_id_of_its_own() {
    let reading = plan("KQQA | GOING2 SBJ V3 MXE INTO4 | KQQB");
    let mut ids: Vec<&str> = reading.waypoints.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids[0], "00000000-0000-4000-8000-0000000000FF");
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count);
    assert!(PointIds::starting_at("not a UUID").is_none());
}

/// The points and the unread words of a route, in their order.
fn content(state: &FlightPlanState) -> (String, Vec<String>) {
    let words = state.unread.words.iter().map(|word| word.text.clone());
    (idents(&state.waypoints), words.collect())
}

#[track_caller]
fn assert_reads_back(state: &FlightPlanState, edit: &str) {
    let text = written(state);
    let again = state_of(plan(&text));
    assert_eq!(content(&again), content(state), "{edit}: {text}");
    assert_eq!(written(&again), text, "{edit}");
}

/// Edits a route in every way, and reads the text of each result.
fn assert_edits_read_back(fields: &str) {
    let route = state_of(plan(fields));
    assert_eq!(written(&route), fields);
    let mut here: FlightPlanWaypoint = plan("KQQA | HERE | KQQB").waypoints[1].clone();
    here.id = "HERE".to_owned();
    for index in 0..route.waypoints.len() {
        let without = edited(&route, FlightPlanAction::RemoveWaypointAtIndex { index });
        assert_reads_back(&without, &format!("{fields} without {index}"));
        let waypoint = here.clone();
        let with = edited(
            &route,
            FlightPlanAction::InsertWaypointAtIndex { waypoint, index },
        );
        assert_reads_back(&with, &format!("{fields} with a point at {index}"));
    }
    let back = edited(&route, FlightPlanAction::ReverseRoute);
    assert_reads_back(&back, &format!("{fields} reversed"));
}

#[test]
fn the_text_of_an_edited_route_reads_as_that_route() {
    for fields in [
        "KQQA | SBJ V3 MXE V29 ENO | KQQB",
        "KQQA | NORTH V6 PTW V3 EMI | KQQB",
        "KQQA | SBJ V8 FAR | KQQB",
        "KQQA | SBJ V3 MXE DCT 4030N07500W DCT | KQQB",
        "KQQA | SBJ UL612 MXE FOO V29 ENO | KQQB",
        "KQQA | SBJ/N0150A095 V3 MXE VFR ENO IFR | KQQB",
        "KQQA | SBJ STAY1/0030 SBJ V3 MXE T | KQQB",
        "KQQA | SBJ N51 J15 MXE | KQQB",
        "ZZZZ | SBJ V3 MXE | ZZZZ",
        "KXXY | SBJ V3 MXE | KXXZ",
    ] {
        assert_edits_read_back(fields);
    }
}

#[test]
fn every_part_of_every_airway_reads_back_after_an_edit() {
    let database = procedures();
    for (airway, fixes) in AIRWAYS.iter().filter(|(airway, _)| *airway != "J15") {
        for from in *fixes {
            for to in fixes.iter().filter(|to| *to != from) {
                assert!(database.expand_airway(airway, from, to, false).is_some());
                assert_edits_read_back(&format!("KQQA | {from} {airway} {to} | KQQB"));
            }
        }
    }
}
