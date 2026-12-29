//! Points that the caller brings along beside the published ones.

use super::{idents, read_request, words};
use crate::navdata::search::UserPoint;
use crate::route_reading::{PointIds, RouteReadRequest, RouteReading, RouteText};

#[test]
fn a_saved_point_does_not_hide_a_published_one_in_a_flight_plan() {
    let saved = |ident: &str| UserPoint {
        key: format!("usr:earth:{ident}"),
        ident: ident.to_owned(),
        name: "Mine".to_owned(),
        latitude_deg: 45.5,
        longitude_deg: -80.5,
        altitude_datum_m: 0.0,
        is_airport: false,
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
    let names = |reading: RouteReading| -> Vec<String> {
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
fn the_procedures_of_an_airport_that_the_caller_knows_are_followed() {
    let read_with = |is_airport| {
        read_request(&RouteReadRequest {
            text: RouteText::Typed {
                words: words("KQQA GOING2 SBJ"),
                route: Vec::new(),
                place: 0,
                departure: None,
            },
            point_ids: PointIds::starting_at("00000000-0000-4000-8000-000000000000").unwrap(),
            user_points: vec![UserPoint {
                key: "sim".to_owned(),
                ident: "KQQA".to_owned(),
                name: "Own record".to_owned(),
                latitude_deg: 40.5,
                longitude_deg: -74.0,
                altitude_datum_m: 0.0,
                is_airport,
            }],
            near: None,
            can_use_navdata: true,
            now_utc_s: 1_000.0,
        })
    };
    let reading = read_with(true);
    assert_eq!(idents(&reading.waypoints), "KQQA CLIMB GATE SBJ");
    assert_eq!(reading.waypoints[0].name, "Own record");
    assert_eq!(read_with(false).unresolved, ["GOING2"]);
}
