//! Clearances with plain language in them, and with points that the data does not have.

use super::super::{FiledFlight, read_atc_amendment};
use crate::plan::airways::RouteData;
use crate::plan::test_records::v29;

/// Data of the United States, with the airports of the world.
struct Domestic;

impl RouteData for Domestic {
    fn airway_points(&self, airway: &str, from: &str, to: &str) -> Option<Vec<String>> {
        v29(airway, from, to)
    }

    fn covers(&self, aerodrome: &str) -> bool {
        aerodrome.starts_with('K')
    }

    fn has_point(&self, name: &str) -> bool {
        // `DAY` and `HON` are navaids in Ohio and South Dakota.
        let enroute = ["ENO", "BLARE", "SMYRA", "DQO", "SBY", "CYN", "DAY", "HON"];
        let airports = ["KDOV", "KPNE", "KTTN", "EGLL", "EGCC"];
        enroute.contains(&name) || airports.contains(&name)
    }
}

/// The route, and the words that were not read, for a flight from KDOV to KPNE.
fn read(text: &str) -> [String; 2] {
    read_between(["KDOV", "KPNE"], text)
}

fn read_between([departure, destination]: [&str; 2], text: &str) -> [String; 2] {
    let flight = FiledFlight {
        aircraft_id: Some("N918SK".to_owned()),
        departure: Some(departure),
        destination: Some(destination),
        route: "ENO V29 DQO",
    };
    let read = read_atc_amendment(text, &flight, &Domestic);
    [read.route_raw, read.unread.join(", ")]
}

#[test]
fn plain_language_does_not_enter_the_route() {
    for (text, route, unread) in [
        (
            "CLEARED TO KPNE VIA ENO V29 DQO, MAINTAIN 5000. HAVE A GOOD DAY",
            "ENO V29 DQO",
            "HAVE A GOOD DAY",
        ),
        (
            "CLEARED TO KPNE VIA ENO V29 DQO HAVE A GOOD DAY",
            "ENO V29 DQO",
            "HAVE A GOOD DAY",
        ),
        ("ENO V29 DQO GOOD DAY", "ENO V29 DQO", "GOOD DAY"),
        (
            "CLEARED TO KPNE VIA ENO V29 DQO. GND 121.9. NO DELAY",
            "ENO V29 DQO",
            "GND 121.9, NO DELAY",
        ),
        (
            "CLEARED TO KPNE VIA ENO V29 DQO THEN DIRECT. BYE",
            "ENO V29 DQO",
            "BYE",
        ),
        (
            "HELLO N918SK CLEARED TO KPNE VIA ENO V29 DQO",
            "ENO V29 DQO",
            "HELLO",
        ),
    ] {
        assert_eq!(read(text), [route, unread], "{text}");
    }
}

#[test]
fn a_point_that_the_data_does_not_have_stays_where_the_route_goes_on() {
    for route in [
        "ENO XYZZY DQO",
        "ENO XYZZY PLUGH DQO",
        "XYZZY V29 DQO",
        "ENO V29 XYZZY",
        "ENO DCT XYZZY",
        "ENO XYZZY DCT DQO",
    ] {
        let text = format!("CLEARED TO KPNE VIA {route}, MAINTAIN 5000");
        assert_eq!(read(&text), [route, ""], "{route}");
    }
    assert_eq!(
        read("CLEARED TO KPNE VIA ENO, XYZZY, THEN DQO"),
        ["ENO XYZZY DQO", ""]
    );
    assert_eq!(
        read("CLEARED TO KTTN VIA ENO XYZZY KTTN"),
        ["ENO XYZZY", ""]
    );
}

#[test]
fn a_flight_that_leaves_the_data_keeps_every_point() {
    let route = "ABBOT BKY WELIN";
    for ends in [["EGLL", "EGCC"], ["KDOV", "EGCC"], ["EGLL", "KPNE"]] {
        for text in [
            route.to_owned(),
            format!("CLEARED TO {} VIA {route} HON", ends[1]),
        ] {
            let [read, unread] = read_between(ends, &text);
            assert!(read.starts_with(route), "{text}: {read}");
            assert_eq!(unread, "", "{text}");
        }
    }
}

#[test]
fn a_lone_unknown_word_is_not_a_route() {
    assert_eq!(read("REROUTE XYZZY"), ["", "XYZZY"]);
    assert_eq!(
        read_between(["EGLL", "EGCC"], "REROUTE XYZZY"),
        ["XYZZY", ""]
    );
}
