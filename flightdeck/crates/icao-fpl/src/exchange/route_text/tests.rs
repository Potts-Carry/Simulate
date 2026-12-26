use crate::exchange::{
    ExportWaypoint, ParsedExchangeRoute, build_foreflight_launch_url, parse_route_text_or_url,
};

fn read(text: &str) -> ParsedExchangeRoute {
    parse_route_text_or_url(text).unwrap()
}

/// Speed and level as Item 15 writes them, and what is said about them.
fn cruise(text: &str) -> [String; 3] {
    let read = read(text);
    let speed = read.flight.cruising_speed.map(|speed| speed.to_icao());
    let level = read.flight.cruising_level.map(|level| level.to_icao());
    [
        speed.unwrap_or_default(),
        level.unwrap_or_default(),
        read.flight_note,
    ]
}

#[test]
fn a_link_that_this_app_builds_brings_its_cruise_back() {
    let waypoints = ["KDOV", "ENO", "KPNE"].map(|ident| ExportWaypoint {
        ident: ident.to_owned(),
        garmin_type: "INT".to_owned(),
        region: String::new(),
        name: String::new(),
        latitude_deg: 39.0,
        longitude_deg: -75.0,
        altitude_datum_m: 0.0,
        altitude_label: None,
        turn_badge: None,
    });
    for (knots, feet, expected) in [
        (
            Some(115.4),
            Some(5500),
            ["N0115", "A055", "Cruise N0115 A055."],
        ),
        (
            Some(450.0),
            Some(35_000),
            ["N0450", "F350", "Cruise N0450 F350."],
        ),
        (Some(115.0), None, ["N0115", "", "Cruise N0115."]),
        (None, Some(5500), ["", "A055", "Cruise A055."]),
        (None, None, ["", "", ""]),
    ] {
        let link = build_foreflight_launch_url(&waypoints, knots, feet).unwrap();
        assert_eq!(cruise(&link), expected, "{link}");
        assert_eq!(read(&link).tokens, ["KDOV", "ENO", "KPNE"], "{link}");
    }
}

#[test]
fn units_and_decimals_are_converted() {
    for (text, expected) in [
        (
            "KDOV KPNE 100mph 5500.0ft",
            ["N0087", "A055", "Cruise N0087 A055."],
        ),
        ("KDOV KPNE 114.6kt", ["N0115", "", "Cruise N0115."]),
        (
            "115kts 5500ft KDOV KPNE",
            ["N0115", "A055", "Cruise N0115 A055."],
        ),
    ] {
        assert_eq!(cruise(text), expected, "{text}");
    }
}

#[test]
fn a_quantity_that_is_not_the_cruise_is_named() {
    for (text, expected) in [
        (
            "KDOV KPNE 115kts 10.5gph 5500ft",
            [
                "N0115",
                "A055",
                "Cruise N0115 A055. Not taken over: 10.5GPH.",
            ],
        ),
        (
            "KDOV KPNE 115kts 120kts 0kts",
            ["N0115", "", "Cruise N0115. Not taken over: 120KTS, 0KTS."],
        ),
        // The group of Item 15 says it already.
        (
            "N0120A060 KDOV KPNE 115kts 5500ft",
            [
                "N0120",
                "A060",
                "Cruise N0120 A060. Not taken over: 115KTS, 5500FT.",
            ],
        ),
        // This can be the altitude to cross ENO at.
        ("KDOV ENO 3000ft KPNE", ["", "", "Not taken over: 3000FT."]),
        ("KDOV KPNE 50ft", ["", "", "Not taken over: 50FT."]),
        ("KDOV KPNE 1.2.3ft", ["", "", "Not taken over: 1.2.3FT."]),
    ] {
        assert_eq!(cruise(text), expected, "{text}");
    }
}
