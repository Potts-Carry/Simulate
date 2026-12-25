//! Routes in one piece that no flight plan holds: typed by a pilot, or listed in a file.

use crate::flight_plan::{
    WaypointAltitudeConstraint, WaypointKind, WaypointTurnDirection, WaypointTurnType,
};
use icao_fpl::exchange::ExchangeWaypoint;

use super::fixture::{idents, plan, read, state_of, written};
use super::{RouteText, words};
use crate::route_reading::RouteReading;

fn whole(text: &str) -> RouteReading {
    read(RouteText::Whole { words: words(text) })
}

#[test]
fn a_typed_route_keeps_every_word_that_is_not_known() {
    for (text, fields, unresolved) in [
        ("KQQA SBJ V3 MXE KQQB", "KQQA | SBJ V3 MXE | KQQB", ""),
        ("KQQA FOOOO SBJ KQQB", "KQQA | FOOOO SBJ | KQQB", "FOOOO"),
        ("KQQA SBJ V29 PTW KQQB", "KQQA | SBJ V29 PTW | KQQB", "V29"),
        ("KXXY SBJ KXXZ", "KXXY | SBJ | KXXZ", "KXXY KXXZ"),
        ("KQQA SBJ FOOOO", "KQQA | SBJ FOOOO | -", "FOOOO"),
        ("KQQA V3 KQQB", "KQQA | V3 | KQQB", "V3"),
    ] {
        let reading = whole(text);
        assert_eq!(reading.unresolved.join(" "), unresolved, "{text}");
        assert_eq!(written(&state_of(reading)), fields, "{text}");
    }
}

#[test]
fn a_typed_route_finds_airports_by_the_names_that_pilots_use() {
    let reading = whole("EWR SBJ LHR");
    assert_eq!(idents(&reading.waypoints), "KEWR SBJ EGLL");
    assert!(reading.unresolved.is_empty());
    assert_eq!(written(&state_of(reading)), "KEWR | SBJ | EGLL");
    let crossed = &whole("KQQA SBJ@5000 KQQB").waypoints[1];
    assert_eq!(
        crossed.altitude_constraint,
        WaypointAltitudeConstraint::At { feet: 5_000 }
    );
}

#[test]
fn a_typed_text_without_a_point_is_only_words() {
    let reading = whole("NEVER HEARD");
    assert!(reading.waypoints.is_empty());
    assert_eq!(reading.unresolved, ["NEVER", "HEARD"]);
}

fn listed(name: &str, kind: &str, position: Option<(f64, f64)>, comment: &str) -> ExchangeWaypoint {
    ExchangeWaypoint {
        identifier: name.to_owned(),
        garmin_type: kind.to_owned(),
        latitude_deg: position.map(|(latitude, _)| latitude),
        longitude_deg: position.map(|(_, longitude)| longitude),
        comment: comment.to_owned(),
        ..ExchangeWaypoint::default()
    }
}

fn file(points: Vec<ExchangeWaypoint>) -> RouteReading {
    read(RouteText::Listed { points })
}

#[test]
fn a_listed_point_without_a_position_keeps_its_place() {
    let reading = file(vec![
        listed("KQQA", "AIRPORT", None, ""),
        listed("NOWHR", "INT", None, ""),
        listed("SBJ", "VOR", None, ""),
        listed("KXXZ", "AIRPORT", None, ""),
    ]);
    assert_eq!(idents(&reading.waypoints), "KQQA SBJ");
    assert_eq!(reading.unresolved, ["NOWHR", "KXXZ"]);
    assert_eq!(written(&state_of(reading)), "KQQA | NOWHR SBJ | KXXZ");
}

#[test]
fn a_listed_position_tells_which_point_is_meant() {
    let points = file(vec![
        listed("EWR", "AIRPORT", Some((40.69, -74.17)), ""),
        listed("FAR", "INT", Some((20.0, -160.0)), ""),
        listed(
            "SBJ",
            "VOR",
            Some((10.0, 10.0)),
            "Mine | ALT:>=3000 | TURN:FO·L",
        ),
    ])
    .waypoints;
    let seen: Vec<_> = points
        .iter()
        .map(|point| {
            (
                point.ident.as_str(),
                point.kind,
                point.longitude_deg.round(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("KEWR", WaypointKind::Airport, -74.0),
            ("FAR", WaypointKind::Fix, -160.0),
            ("SBJ", WaypointKind::Vor, 10.0),
        ]
    );
    let mine = &points[2];
    assert_eq!(mine.point_key, "fpl:SBJ:10.0000,10.0000");
    assert_eq!(mine.name, "Mine");
    assert_eq!(mine.turn_type, WaypointTurnType::FlyOver);
    assert_eq!(mine.turn_direction, WaypointTurnDirection::Left);
    assert_eq!(
        mine.altitude_constraint,
        WaypointAltitudeConstraint::AtOrAbove { feet: 3_000 }
    );
}

#[test]
fn a_listed_name_that_no_flight_plan_can_have_is_not_looked_up() {
    let reading = file(vec![
        listed("KQQA", "AIRPORT", None, ""),
        listed("13TDE180020", "USER WPT", None, ""),
        listed("KQQB", "AIRPORT", None, ""),
    ]);
    assert_eq!(idents(&reading.waypoints), "KQQA KQQB");
    assert_eq!(reading.unresolved, ["13TDE180020"]);
}

#[test]
fn a_procedure_says_which_of_its_points_have_no_position() {
    let typed_into = |route: &str| {
        read(RouteText::Typed {
            words: words("HOLED1"),
            route: whole(route).waypoints,
            place: 1,
            departure: None,
        })
    };
    for reading in [
        whole("KQQA HOLED1 GATE SBJ KQQB"),
        plan("KQQA | HOLED1 GATE SBJ | KQQB"),
        typed_into("KQQA GATE SBJ KQQB"),
    ] {
        assert_eq!(idents(&reading.waypoints), "KQQA CLIMB GATE SBJ KQQB");
        // Every word was read, so there is none to look at.
        assert!(reading.unresolved.is_empty(), "{:?}", reading.unresolved);
        assert_eq!(
            reading.missing_points_note.as_deref(),
            Some(
                "SID HOLED1 goes through LOST, which has no position in the navigation data. The \
                 route leaves it out."
            )
        );
    }
    let complete = whole("KQQA GOING2 GATE SBJ KQQB");
    assert_eq!(complete.missing_points_note, None);
}
