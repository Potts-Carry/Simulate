//! Phrases of the FAA orders and of data link clearances, for a flight filed `ENO V29 DQO`.

use super::super::super::{FiledFlight, ParsedAtcAmendment, read_atc_amendment};
use crate::icao::CruisingLevel;
use crate::plan::airways::RouteData;
use crate::plan::test_records::v29;

/// `is_complete` data knows every point of the United States. Without it any word can be a point.
struct Records {
    is_complete: bool,
}

impl RouteData for Records {
    fn airway_points(&self, airway: &str, from: &str, to: &str) -> Option<Vec<String>> {
        v29(airway, from, to)
    }

    fn covers(&self, aerodrome: &str) -> bool {
        self.is_complete && aerodrome.starts_with('K')
    }

    fn has_point(&self, name: &str) -> bool {
        // `MILES` and `KNOTS` are fixes of the United States.
        let points = [
            "ENO", "BLARE", "SMYRA", "DQO", "SBY", "CYN", "ARD", "SWANN", "MILES", "KNOTS",
        ];
        points.contains(&name) || ["KDOV", "KPNE", "KTTN"].contains(&name)
    }
}

fn read_with(is_complete: bool, text: &str) -> ParsedAtcAmendment {
    let flight = FiledFlight {
        aircraft_id: Some("N918SK".to_owned()),
        departure: Some("KDOV"),
        destination: Some("KPNE"),
        route: "ENO V29 DQO",
    };
    read_atc_amendment(text, &flight, &Records { is_complete })
}

/// Reads the text with and without data that knows the names, which has to give the same.
fn read(text: &str) -> ParsedAtcAmendment {
    let known = read_with(true, text);
    let unknown = read_with(false, text);
    assert_eq!(known, unknown, "{text}");
    known
}

/// Checks the route, the remarks, and the words that were not read.
fn check(cases: &[(&str, &str, &str, &str)]) {
    for (text, route, remarks, unread) in cases {
        let read = read(text);
        assert_eq!(read.route_raw, *route, "{text}");
        assert_eq!(read.remarks.join("; "), *remarks, "{text}");
        assert_eq!(read.unread.join("; "), *unread, "{text}");
    }
}

fn feet(level: Option<CruisingLevel>) -> Option<String> {
    level.map(|level| level.to_string())
}

#[test]
fn a_limit_is_the_place_that_the_phrase_calls_it() {
    check(&[
        (
            "CLEARED TO SWANN WAYPOINT VIA SBY V1",
            "SBY V1 SWANN",
            "Cleared only to SWANN",
            "",
        ),
        // Without `AIRPORT` three letters are a navaid.
        ("CLEARED TO SBY VIA V1", "V1 SBY", "Cleared only to SBY", ""),
        ("CLEARED TO PNE VIA SBY V1 CYN", "SBY V1 CYN", "", ""),
    ]);
    assert_eq!(read("CLEARED TO SBY VIA V1").destination, None);
}

#[test]
fn a_route_to_expect_is_not_cleared() {
    check(&[
        (
            "CLEARED TO SBY VIA V1. EXPECT FURTHER CLEARANCE VIA V1 CYN ARD",
            "V1 SBY",
            "Cleared only to SBY; Expect route V1 CYN ARD",
            "",
        ),
        (
            "EXPECT FURTHER CLEARANCE AT 1530",
            "",
            "",
            "EXPECT FURTHER CLEARANCE AT 1530",
        ),
    ]);
}

#[test]
fn an_amended_portion_goes_into_the_filed_route() {
    check(&[
        (
            "CHANGE DQO TO READ SMYRA V1 ARD",
            "ENO V29 SMYRA V1 ARD",
            "",
            "",
        ),
        // The filed route does not have the old portion.
        (
            "CHANGE V3 SMYRA TO READ SBY V1 SMYRA",
            "",
            "",
            "CHANGE V3 SMYRA TO READ SBY V1 SMYRA",
        ),
        (
            "PORTT ONE DEPARTURE, THEN AS FILED, EXCEPT CHANGE ROUTE TO READ BLARE V1 SMYRA",
            "PORTT1 ENO V29 BLARE V1 SMYRA V29 DQO",
            "",
            "",
        ),
        (
            "CLEARED AS FILED, EXCEPT CHANGE ROUTE TO READ SBY V1 CYN",
            "SBY V1 CYN",
            "CYN was not found on the filed route, so nothing follows it",
            "",
        ),
        // The procedure for an altitude names no route.
        (
            "AMEND ALTITUDE. CROSS SMYRA AT 3000. MAINTAIN FL240",
            "",
            "",
            "CROSS SMYRA AT 3000",
        ),
        (
            "AMEND TRANSITION TO RUNWAY 22 LEFT",
            "",
            "",
            "AMEND TRANSITION TO RUNWAY 22 LEFT",
        ),
        (
            "SUBSTITUTE V1 FROM SBY TO CYN",
            "",
            "",
            "SUBSTITUTE V1 FROM SBY TO CYN",
        ),
    ]);
}

#[test]
fn direct_to_a_filed_point_keeps_the_route_behind_it() {
    check(&[
        (
            "CLEARED DIRECT SMYRA",
            "DCT SMYRA V29 DQO",
            "As filed after SMYRA",
            "",
        ),
        ("CLEARED DIRECT ARD", "DCT ARD", "", ""),
        // A clearance to the destination gives the whole route.
        ("CLEARED TO KPNE VIA DIRECT SMYRA", "DCT SMYRA", "", ""),
        (
            "AFTER SMYRA PROCEED DIRECT ARD",
            "ENO V29 SMYRA DCT ARD",
            "",
            "",
        ),
        ("AT ARD PROCEED DIRECT CYN", "DCT CYN", "", "AT ARD"),
        ("AT FL240 PROCEED DIRECT TO ARD", "DCT ARD", "", "AT FL240"),
    ]);
}

#[test]
fn airways_can_be_written_as_they_are_said() {
    check(&[
        (
            "CLEARED VIA SBY VICTOR 1 CYN Q 75 ARD",
            "SBY V1 CYN Q75 ARD",
            "",
            "",
        ),
        (
            "DIRECT TO THE SBY 310 RADIAL 25 MILE FIX",
            "DCT SBY310025",
            "",
            "",
        ),
        (
            "OFFSET 8 MILES RIGHT OF V29",
            "",
            "",
            "OFFSET 8 MILES RIGHT OF V29",
        ),
    ]);
}

#[test]
fn climbing_by_a_procedure_keeps_the_filed_route() {
    let as_filed = "No route given, so the rest is as filed";
    check(&[
        (
            "CLIMB VIA PORTT4",
            "PORTT4 ENO V29 DQO",
            &format!("Climb via SID; {as_filed}"),
            "",
        ),
        (
            "CLIMB VIA THE PORTT FOUR DEPARTURE, BLARE TRANSITION, EXCEPT MAINTAIN 5000",
            "PORTT4 BLARE V29 DQO",
            &format!("Climb via SID except maintain 5,000 ft; {as_filed}"),
            "",
        ),
        (
            "DESCEND VIA BLUEZ THREE ARRIVAL, LANDING SOUTH",
            "ENO V29 DQO BLUEZ3",
            &format!("Descend via STAR; {as_filed}"),
            "LANDING SOUTH",
        ),
        (
            "DEPART VIA THE PORTT FOUR OBSTACLE DEPARTURE PROCEDURE, THEN AS FILED",
            "PORTT4 ENO V29 DQO",
            "",
            "",
        ),
        (
            "PORTT TWO DEPARTURE TO BLARE; DIRECT DQO; THEN AS FILED",
            "PORTT2 BLARE DCT DQO",
            "",
            "",
        ),
        (
            "CLEARED TO KPNE AIRPORT NO SID ---- THEN AS FILED",
            "ENO V29 DQO",
            "No SID",
            "",
        ),
    ]);
    let climb = read("CLIMB VIA PORTT4 EXCEPT MAINTAIN 5000");
    assert_eq!(feet(climb.initial_level).as_deref(), Some("A050"));
    assert_eq!(feet(climb.cruising_level), None);
}

#[test]
fn a_level_is_taken_only_when_it_is_assigned() {
    for (text, cruise, initial, remarks) in [
        (
            "CLIMB AND MAINTAIN FL230. EXPECT FL350 AT SMYRA",
            "F350",
            "F230",
            "Maintain FL230 at first; Expect FL350 at SMYRA",
        ),
        (
            "MAINTAIN 5000. EXPECT 9000 AT 1530",
            "A090",
            "A050",
            "Maintain 5,000 ft at first; Expect 9,000 ft at 1530",
        ),
        (
            "MAINTAIN 5000. EXPECT 12000 IN 10 MINUTES",
            "A120",
            "A050",
            "Maintain 5,000 ft at first; Expect 12,000 ft in 10 min",
        ),
        (
            "MAINTAIN FL230. EXPECT FL350 10 MILES AFT SMYRA",
            "F350",
            "F230",
            "Maintain FL230 at first; Expect FL350 10 NM after SMYRA",
        ),
        ("CRUISE 6000", "A060", "", "Cruise 6,000 ft"),
        ("DESCEND TO AND MAINTAIN 11000 FT", "A110", "", ""),
        ("MAINTAIN FL230. FL350 IS NOT AVAILABLE", "F230", "", ""),
        ("MAINTAIN 300 KNOTS", "", "", ""),
        ("CLIMB TO REACH 13000 AT 2215", "", "", ""),
        ("MAINTAIN BLOCK FL240 THROUGH FL260", "", "", ""),
    ] {
        let read = read(text);
        assert_eq!(
            feet(read.cruising_level).unwrap_or_default(),
            cruise,
            "{text}"
        );
        assert_eq!(
            feet(read.initial_level).unwrap_or_default(),
            initial,
            "{text}"
        );
        assert_eq!(read.remarks.join("; "), remarks, "{text}");
        assert_eq!(read.route_raw, "", "{text}");
    }
}

#[test]
fn a_data_link_message_gives_the_route_that_it_loads() {
    let from_sid = "PORTT4.BLARE, CLIMB VIA SID\nDPFREQ 118.550\nSQUAWK 0562";
    let remarks = "Climb via SID; Departure 118.550; Squawk 0562";
    check(&[
        (
            &format!(
                "CLEARED ROUTE CLEARANCE\n+LOAD NEW RTE TO KPNE+\n{from_sid}\n----- KDOV SBY V1 CYN KPNE"
            ),
            "PORTT4 BLARE SBY V1 CYN",
            remarks,
            "",
        ),
        // SMYRA is where the loaded part ends, and the flight goes on from there.
        (
            &format!(
                "CLEARED TO SMYRA VIA ROUTE CLEARANCE\n+LOAD NEW RTE TO SMYRA+\nAFT SMYRA REST OF RTE \
                 UNCHNGD.\n{from_sid}\n----- KDOV BLARE V1 SMYRA ./. KPNE"
            ),
            "PORTT4 BLARE V1 SMYRA V29 DQO",
            remarks,
            "",
        ),
        (
            "CLEARED TO SMYRA VIA ROUTE CLEARANCE. AFTER SMYRA REST OF ROUTE UNCHANGED",
            "",
            "The route is only in the message to load",
            "",
        ),
        (
            "AT SMYRA CLEARED ROUTE CLEARANCE\n----- AT SMYRA CLEARED SMYRA V1 ARD.BLUEZ3 KPNE",
            "ENO V29 SMYRA V1 ARD BLUEZ3",
            "",
            "",
        ),
        (
            "ROUTE TOO LONG TO DISPLAY IN TEXT - LOAD ROUTE TO REVIEW",
            "",
            "",
            "ROUTE TOO LONG TO DISPLAY IN TEXT; LOAD ROUTE TO REVIEW",
        ),
        (
            "PORTT4 DEP BLARE TRSN THEN AS FILED, DEP FREQ SEE SID",
            "PORTT4 BLARE V29 DQO",
            "Departure frequency on the SID chart",
            "",
        ),
    ]);
}

#[test]
fn the_departure_airport_behind_other_words_is_no_point_of_the_route() {
    check(&[(
        "PORTT4.BLARE THEN AS FILED. SQUAWK 4321 KDOV",
        "PORTT4 BLARE V29 DQO",
        "Squawk 4321",
        "KDOV",
    )]);
}
