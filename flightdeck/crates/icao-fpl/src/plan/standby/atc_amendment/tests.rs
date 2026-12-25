//! Whole clearances, as a controller reads them out and as a PDC prints them.

use super::phrase::VOCABULARY;
use super::{FiledFlight, ParsedAtcAmendment, read_atc_amendment};
use crate::icao::CruisingLevel;
use crate::plan::no_airways;
use crate::plan::test_records::{ifr_filed, v29};

/// N918SK, KDOV to KPNE, filed `ENO V29 DQO`.
fn for_flight(text: &str) -> ParsedAtcAmendment {
    let record = ifr_filed();
    read_atc_amendment(text, &FiledFlight::of(&record), &v29)
}

fn read(text: &str, departure: Option<&str>, destination: Option<&str>) -> ParsedAtcAmendment {
    let flight = FiledFlight {
        departure,
        destination,
        ..FiledFlight::default()
    };
    read_atc_amendment(text, &flight, &no_airways)
}

/// Route, cruising level, initial level, words not read.
fn summary(read: &ParsedAtcAmendment) -> [String; 4] {
    let level = |level: Option<CruisingLevel>| level.map_or_else(String::new, |l| l.to_icao());
    [
        read.route_raw.clone(),
        level(read.cruising_level),
        level(read.initial_level),
        read.unread.join(", "),
    ]
}

#[test]
fn a_printed_departure_clearance() {
    let read = for_flight(
        "PDC: N918SK 4321 KDOV\n\
         CLRD TO KPNE AIRPORT VIA\n\
         +PORTT4 DEPARTURE BLARE TRANSITION+\n\
         THEN AS FILED\n\
         CLIMB VIA SID EXCEPT MAINT 3000\n\
         EXPECT 6000 10 MIN AFTER DEP\n\
         DEP FREQ 132.425 SQUAWK 4321\n\
         CONTACT DOVER GROUND 121.9 WHEN READY",
    );
    assert_eq!(
        summary(&read),
        [
            "PORTT4 BLARE V29 DQO",
            "A060",
            "A030",
            "4321, CONTACT DOVER GROUND 121.9 WHEN READY"
        ]
    );
    assert_eq!(read.destination, None);
    assert_eq!(
        read.note(),
        "Pasted from the clipboard · Climb via SID except maintain 3,000 ft · \
         Expect 6,000 ft 10 min after departure · Departure 132.425 · Squawk 4321 · \
         Not read: 4321, CONTACT DOVER GROUND 121.9 WHEN READY"
    );
}

#[test]
fn a_clearance_as_a_controller_reads_it() {
    let read = for_flight(
        "Skylane 918SK, cleared to the KTTN airport via radar vectors SBY, V1, CYN, then direct. \
         Maintain three thousand, expect flight level 240 ten minutes after departure, \
         departure frequency is 126.82, squawk 4271.",
    );
    assert_eq!(
        summary(&read),
        [
            "SBY V1 CYN",
            "F240",
            "",
            "SKYLANE, 918SK, RADAR VECTORS, MAINTAIN THREE THOUSAND"
        ]
    );
    assert_eq!(read.destination.as_deref(), Some("KTTN"));
    assert_eq!(
        read.remarks,
        [
            "Expect FL240 10 min after departure",
            "Departure 126.825",
            "Squawk 4271"
        ]
    );
}

#[test]
fn each_phrase_of_a_route() {
    for (text, route) in [
        ("CLEARED TO KPNE AS FILED", "ENO V29 DQO"),
        ("CLEARED FLIGHT PLANNED ROUTE", "ENO V29 DQO"),
        ("CLR TO KPNE VIA SBY V1 CYN", "SBY V1 CYN"),
        ("CLEARED FROM KDOV TO KPNE VIA SBY V1 CYN", "SBY V1 CYN"),
        ("DOVER CLEARS N918SK TO KPNE, DIRECT", "DCT"),
        (
            "CLEARED PORTT FOUR DEPARTURE, THEN AS FILED",
            "PORTT4 ENO V29 DQO",
        ),
        (
            "PORTT 4 DEPARTURE, SMYRA TRANSITION, AS FILED",
            "PORTT4 SMYRA V29 DQO",
        ),
        (
            "CLEARED BIG2A DEPARTURE, FLIGHT PLANNED ROUTE",
            "BIG2A ENO V29 DQO",
        ),
        (
            "AS FILED, BLUEZ THREE ARRIVAL, ARD TRANSITION",
            "ENO V29 DQO ARD BLUEZ3",
        ),
        ("CLEARED DIRECT DQO", "DCT DQO"),
        (
            "N918SK, PROCEED DIRECT TO SMYRA, REST OF ROUTE UNCHANGED",
            "DCT SMYRA V29 DQO",
        ),
        ("CLRD DIRECT DQO THEN DIRECT ARD", "DCT DQO DCT ARD"),
        (
            "RECLEARED SBY V1 CYN, REST OF CLEARANCE UNCHANGED",
            "SBY V1 CYN ENO V29 DQO",
        ),
        ("RECLEARED SBY V1 SMYRA TO DQO", "SBY V1 SMYRA DQO"),
        (
            "RECLEARED VIA SBY V1 BLARE TO SMYRA REST OF CLEARANCE UNCHANGED",
            "SBY V1 BLARE SMYRA V29 DQO",
        ),
        ("-PORTT4 ENO- V29 - DQO", "PORTT4 ENO V29 DQO"),
        ("-PORTT4 ENO- ENO V29 DQO", "PORTT4 ENO V29 DQO"),
        ("+SBY V1+ CYN", "SBY V1 CYN"),
        ("FULL ROUTE CLEARANCE: SBY V1 CYN", "SBY V1 CYN"),
        ("CLEARED PORTT4 DEPARTURE", "PORTT4 ENO V29 DQO"),
        ("CLEARED BLUEZ3 ARRIVAL", "ENO V29 DQO BLUEZ3"),
        ("KDOV.PORTT4.ENO.V29.DQO..KPNE", "PORTT4 ENO V29 DQO"),
        ("KDOV./.BLARE..ARD..KPNE/0045", "ENO V29 BLARE ARD"),
        ("KDOV..SMYRA./.KPNE/0045", "SMYRA V29 DQO"),
        ("ENO V29 DQO/N0120A060 KPNE/0045", "ENO V29 DQO/N0120A060"),
        ("SBY 40.58/-74.70 CYN", "SBY 40.58/-74.70 CYN"),
    ] {
        let read = for_flight(text);
        assert_eq!(read.route_raw, route, "{text}");
        assert_eq!(read.destination, None, "{text}");
        assert_eq!(read.cruising_level, None, "{text}");
        let unread = if text.starts_with("DOVER") {
            "DOVER"
        } else {
            ""
        };
        assert_eq!(read.unread.join(", "), unread, "{text}");
    }
}

#[test]
fn each_phrase_of_a_level() {
    for (text, cruising, initial) in [
        ("MAINTAIN 6000", "A060", ""),
        ("MAINT FL240", "F240", ""),
        ("CLIMB TO FLIGHT LEVEL 240", "F240", ""),
        ("DESCEND AND MAINTAIN 5,000 FEET", "A050", ""),
        (
            "MAINTAIN 3000, EXPECT 6000 10 MINUTES AFTER DEPARTURE",
            "A060",
            "A030",
        ),
        (
            "EXPECT 6000 10 MIN AFTER DEP, MAINTAIN 3000",
            "A060",
            "A030",
        ),
        (
            "MAINTAIN 3000 THEN CLIMB AND MAINTAIN FL240",
            "F240",
            "A030",
        ),
        ("RECLEARED FLIGHT LEVEL 180", "F180", ""),
        ("MAINT 5000FT EXP FL350 10 MIN AFT DP", "F350", "A050"),
        ("N0120A060", "A060", ""),
        ("CLIMB VIA SID", "", ""),
        ("CLB VIA SID EXC MAINT 5000", "", "A050"),
        ("CLIMB VIA SID TO 5000", "", "A050"),
        ("CLIMB VIA THE SID EXCEPT MAINTAIN 5,000", "", "A050"),
        (
            "CLIMB VIA SID EXCEPT MAINTAIN 5000, EXPECT FL240",
            "F240",
            "A050",
        ),
    ] {
        assert_eq!(
            summary(&for_flight(text)),
            ["", cruising, initial, ""],
            "{text}"
        );
    }
}

#[test]
fn a_level_alone_changes_no_route() {
    let plan = ifr_filed().plan;
    let read = for_flight("RECLEARED FL080");
    assert!(!read.changes_nothing());
    let amended = read.applied_to(&plan);
    assert_eq!(amended.route_raw, "ENO V29 DQO");
    assert_eq!(amended.cruising_level, CruisingLevel::FlightLevel(80));
    assert_eq!(amended.destination, plan.destination);

    let rerouted = for_flight("CLEARED TO KTTN VIA DIRECT").applied_to(&plan);
    assert_eq!(rerouted.route_raw, "DCT");
    assert_eq!(rerouted.destination.unwrap().as_str(), "KTTN");
    assert!(for_flight("SQUAWK 4321").changes_nothing());
}

#[test]
fn words_that_are_not_understood_are_named_and_kept_out_of_the_route() {
    for (text, route, unread) in [
        (
            "CLEARED TO KPNE VIA SBY V1 CYN. HOLD EAST OF CYN. MAINTAIN 6000",
            "SBY V1 CYN",
            "HOLD EAST OF CYN",
        ),
        (
            "SBY V1 CYN CROSS CYN AT 5000 SQUAWK 4321",
            "SBY V1 CYN",
            "CROSS CYN AT 5000",
        ),
        ("SBY V1 CYN GOODDAY", "SBY V1 CYN", "GOODDAY"),
        (
            "SBY V1 CYN MAINTAIN BLOCK 5000 TO 7000",
            "SBY V1 CYN",
            "MAINTAIN BLOCK 5000 TO 7000",
        ),
        ("SBY V1 CYN SQUAWK 9999", "SBY V1 CYN", "SQUAWK 9999"),
        (
            "EXPECT FURTHER CLEARANCE AT 1530",
            "",
            "EXPECT FURTHER CLEARANCE AT 1530",
        ),
        (
            "CLEARED TO BOSTON LOGAN AIRPORT VIA SBY V1 CYN",
            "SBY V1 CYN",
            "TO BOSTON LOGAN AIRPORT",
        ),
        (
            "CLEARED TO DOVER AIRPORT VIA SBY V1 CYN",
            "SBY V1 CYN",
            "TO DOVER AIRPORT",
        ),
        ("KDOV./.SBY..KPNE", "SBY", "./."),
        // Not the frequency of departure control.
        (
            "SBY V1 CYN. GROUND FREQUENCY 121.9",
            "SBY V1 CYN",
            "GROUND FREQUENCY 121.9",
        ),
        (
            "SBY V1 CYN SQK 4321 CTC GND 121.9",
            "SBY V1 CYN",
            "CTC GND, 121.9",
        ),
    ] {
        let read = for_flight(text);
        assert_eq!(read.route_raw, route, "{text}");
        assert_eq!(read.unread.join(", "), unread, "{text}");
    }
    let unfiled = read("CLEARED AS FILED", Some("KDOV"), Some("KPNE"));
    assert_eq!(unfiled.route_raw, "");
    assert_eq!(unfiled.unread, ["AS FILED"]);
}

#[test]
fn no_word_of_a_clearance_is_ever_a_point() {
    for word in VOCABULARY.split(' ') {
        let read = for_flight(&format!("SBY V1 CYN SQUAWK 4321 {word}"));
        assert_eq!(read.route_raw, "SBY V1 CYN", "{word}");
        assert_eq!(read.unread, [word], "{word}");
    }
    for word in [
        "CLEARED",
        "CLRD",
        "RECLEARED",
        "PROCEED",
        "VIA",
        "THEN",
        "THE",
        "AND",
        "AIRPORT",
        "ARPT",
        "ROUTE",
        "REROUTE",
        "AMENDED",
        "PDC",
    ] {
        assert_eq!(
            for_flight(&format!("AS FILED {word}")).route_raw,
            "ENO V29 DQO",
            "{word}"
        );
    }
}

#[test]
fn a_fix_as_the_limit_is_not_the_destination() {
    let read = for_flight("CLEARED TO SWANN VIA SBY V1");
    assert_eq!(read.route_raw, "SBY V1 SWANN");
    assert_eq!(read.destination, None);
    assert_eq!(read.remarks, ["Cleared only to SWANN"]);
}

#[test]
fn an_expected_route_is_not_flown_yet() {
    let read = for_flight("CLEARED TO KPNE AS FILED. EXPECT ROUTE SBY V1 CYN. SQUAWK 4321");
    assert_eq!(read.route_raw, "ENO V29 DQO");
    assert_eq!(read.remarks, ["Expect route SBY V1 CYN", "Squawk 4321"]);
}

#[test]
fn only_a_number_with_a_letter_is_an_airway_between_two_points() {
    let read = |text| summary(&for_flight(text));
    assert_eq!(read("SBY A301 CYN"), ["SBY A301 CYN", "", "", ""]);
    assert_eq!(read("SBY V1 CYN A080"), ["SBY V1 CYN", "A080", "", ""]);
    assert_eq!(
        read("SBY V1 CYN A301 SQUAWK 4321"),
        ["SBY V1 CYN", "F301", "", ""].map(|s| if s == "F301" { "A301" } else { s })
    );
}

#[test]
fn pasted_formats() {
    let pdc = read(
        "CLEARED TO KBOS VIA KDOV DCT SBJ V3 PUT KBOS, MAINTAIN FL240.",
        Some("KDOV"),
        Some("KBOS"),
    );
    assert_eq!(pdc.route_raw, "DCT SBJ V3 PUT");
    assert_eq!(pdc.cruising_level, Some(CruisingLevel::FlightLevel(240)));
    assert_eq!(pdc.destination, None);
    assert_eq!(pdc.departure, None);

    let reroute_dest = read(
        "CLEARED TO KPVD VIA DCT PUT V16 KPVD CLIMB AND MAINTAIN 7,000 FT",
        Some("KDOV"),
        Some("KBOS"),
    );
    assert_eq!(reroute_dest.route_raw, "DCT PUT V16");
    assert_eq!(
        reroute_dest.cruising_level,
        Some(CruisingLevel::AltitudeHundredsFt(70))
    );
    assert_eq!(reroute_dest.destination.as_deref(), Some("KPVD"));

    let amended = read(
        "AMENDED ROUTE: kdov dct mxe q75 descEnd and maintain 5000 kbos",
        Some("KDOV"),
        Some("KBOS"),
    );
    assert_eq!(amended.route_raw, "DCT MXE Q75");
    assert_eq!(
        amended.cruising_level,
        Some(CruisingLevel::AltitudeHundredsFt(50))
    );

    let prefixed = read("ROUTE: DCT ENO V16 A070", None, None);
    assert_eq!(prefixed.route_raw, "DCT ENO V16");
    assert_eq!(
        prefixed.cruising_level,
        Some(CruisingLevel::AltitudeHundredsFt(70))
    );

    let reroute = read("REROUTE: DCT SBJ FL240 V3", None, None);
    assert_eq!(reroute.route_raw, "DCT SBJ V3");
    assert_eq!(
        reroute.cruising_level,
        Some(CruisingLevel::FlightLevel(240))
    );

    // JSON serde uses camelCase field names.
    let val = serde_json::to_value(&reroute_dest).unwrap();
    assert_eq!(val["routeRaw"], "DCT PUT V16");
    assert_eq!(val["destination"], "KPVD");
    assert!(val.get("cruisingLevel").is_some());
}

#[test]
fn a_route_the_text_leaves_out_is_announced() {
    let rest = "No route given, so the rest is as filed";
    for text in ["CLEARED PORTT4 DEPARTURE", "CLEARED BLUEZ3 ARRIVAL"] {
        assert_eq!(for_flight(text).remarks, [rest], "{text}");
    }
    for text in [
        "CLEARED PORTT4 DEPARTURE THEN AS FILED",
        "PORTT4 DEPARTURE SBY V1 CYN",
        "CLEARED TO KPNE AS FILED, BLUEZ3 ARRIVAL",
    ] {
        assert!(for_flight(text).remarks.is_empty(), "{text}");
    }
}

#[test]
fn a_point_that_is_not_on_the_filed_route_is_announced() {
    let remark =
        |point: &str| format!("{point} was not found on the filed route, so all of it follows");
    let text = "PROCEED DIRECT BLARE, REST OF ROUTE UNCHANGED";
    let found = for_flight(text);
    assert_eq!(found.route_raw, "DCT BLARE V29 DQO");
    assert!(found.remarks.is_empty());

    let record = ifr_filed();
    let unknown = read_atc_amendment(text, &FiledFlight::of(&record), &no_airways);
    assert_eq!(unknown.route_raw, "DCT BLARE ENO V29 DQO");
    assert_eq!(unknown.remarks, [remark("BLARE")]);
    assert!(unknown.note().contains(&remark("BLARE")));

    let before = for_flight("SBY V1 CYN THEN AS FILED");
    assert_eq!(before.route_raw, "SBY V1 CYN ENO V29 DQO");
    assert_eq!(before.remarks, [remark("CYN")]);
}

#[test]
fn a_runway_is_not_part_of_the_route() {
    for (text, route, unread) in [
        (
            "CLEARED TO KPNE VIA PORTT4 DEPARTURE RWY22L THEN AS FILED",
            "PORTT4 ENO V29 DQO",
            "RWY22L",
        ),
        (
            "CLEARED TO KPNE VIA PORTT4 DEPARTURE RWY 22L, THEN AS FILED",
            "PORTT4 ENO V29 DQO",
            "RWY 22L",
        ),
        (
            "CLEARED TO KPNE VIA SBY V1 CYN ILS4R BLUEZ3 ARRIVAL",
            "SBY V1 CYN BLUEZ3",
            "ILS4R",
        ),
    ] {
        let read = for_flight(text);
        assert_eq!(read.route_raw, route, "{text}");
        assert_eq!(read.unread, [unread], "{text}");
    }
}

#[test]
fn a_flight_number_is_not_taken_for_a_procedure() {
    let read = for_flight("DAL12A THEN AS FILED");
    assert_eq!(read.route_raw, "DAL12A ENO V29 DQO");
    let remark = "DAL12A was not found on the filed route, so all of it follows";
    assert_eq!(read.remarks, [remark]);

    let read = for_flight("CLEARED TO KPNE VIA SBY V1 CYN JBU12 BLUEZ3 ARRIVAL");
    assert_eq!(read.route_raw, "SBY V1 CYN JBU12 BLUEZ3");

    let read = for_flight("CLEARED TO KPNE VIA LEK2B THEN AS FILED");
    assert_eq!(read.route_raw, "LEK2B ENO V29 DQO");
    assert!(read.remarks.is_empty());
}
