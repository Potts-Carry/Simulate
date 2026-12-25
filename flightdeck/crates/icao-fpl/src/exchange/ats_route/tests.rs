//! Routes read from `FPL` messages.

use super::read_ats_message;
use crate::exchange::{ParsedExchangeRoute, parse_route_text_or_url};
use crate::icao::AerodromeLocation;
use crate::plan::test_records::{T0, ifr_draft};

fn route(message: &str) -> Option<String> {
    read_ats_message(message).map(|(words, _)| words.join(" "))
}

fn parsed(text: &str) -> ParsedExchangeRoute {
    parse_route_text_or_url(text).unwrap()
}

/// Item 16 and `ALTN/` of a message as the plan takes them over, and what the pilot is told.
fn alternates(destination: &str, other: &str) -> (String, Option<String>, String) {
    let message = format!("(FPL-N1-VG-C172/L-S/C-KEWR1200-N0120A055 SBJ-{destination}-{other})");
    let parsed = parsed(&message);
    let read = parsed.flight.alternates.unwrap();
    let names: Vec<&str> = read.places.iter().map(AerodromeLocation::as_str).collect();
    let note = parsed.flight_note.replace("Cruise N0120 A055. ", "");
    (names.join(" "), read.details, note)
}

#[test]
fn a_message_gives_the_route_from_departure_to_destination() {
    let message = "(FPL-N918SK-IG\n-C182/L-SDFGR/LB1\n-KBOS1530\n\
        -N0140A060 DCT SBJ/N0150A095 V3 MXE JAIKE4\n-KTEB0045 KILG KTTN\n\
        -PBN/B2C2D2 RMK/TRAINING-FLIGHT)";
    let expected = "KBOS SBJ/N0150A095 V3 MXE JAIKE4 KTEB";
    assert_eq!(route(message).as_deref(), Some(expected));
    let addressed = format!(
        "FF KZNYZQZX\n241500 KBOSYFYX\n{}\nNNNN",
        message.to_lowercase()
    );
    assert_eq!(route(&addressed).as_deref(), Some(expected));

    let parsed = parse_route_text_or_url(message).unwrap();
    assert_eq!(parsed.tokens.join(" "), expected);
    assert_eq!(parsed.format_label, "ICAO flight plan message");
}

#[test]
fn a_direct_flight_has_only_its_ends() {
    for speed_and_level in ["N0120VFR", "M084F350", "K0830S1130", "N0110VFR/055"] {
        let message = format!("(FPL-N1-VG-C172/L-S/C-KEWR1200-{speed_and_level} DCT-KTEB0030-0)");
        assert_eq!(route(&message).as_deref(), Some("KEWR KTEB"), "{message}");
    }
}

#[test]
fn a_place_without_an_indicator_is_read_from_field_18() {
    let message = |other: &str| {
        route(&format!(
            "(FPL-N1-VG-C172/L-S/C-ZZZZ1200-N0120A055 SBJ-ZZZZ0030-{other})"
        ))
        .unwrap()
    };
    assert_eq!(
        message("DEP/4030N07415W DEST/MILL FIELD SBJ090015 DOF/261224"),
        "4030N07415W SBJ SBJ090015"
    );
    assert_eq!(message("DEP/N51 DEST/MILL FIELD"), "N51 SBJ ZZZZ");
    assert_eq!(message("0"), "ZZZZ SBJ ZZZZ");
    let in_flight = "(FPL-N1-VG-C172/L-S/C-AFIL1200-N0120A055 SBJ-KTEB0030-DEP/KZNY)";
    assert_eq!(route(in_flight).as_deref(), Some("SBJ KTEB"));
}

#[test]
fn only_a_message_with_a_route_is_one() {
    assert_eq!(route("KEWR SBJ KTEB"), None);
    assert_eq!(route("(FPL-N1-VG-C172/L-S/C-KEWR1200)"), None);
}

#[test]
fn the_message_of_a_plan_reads_back_to_its_route() {
    let mut plan = ifr_draft().plan;
    plan.departure = Some(AerodromeLocation::parse("KDOV").unwrap());
    plan.destination = Some(AerodromeLocation::parse("KPNE").unwrap());
    plan.route_raw = "ENO V29 DQO".to_owned();
    let text = plan.to_ats_message(T0).text;
    assert_eq!(route(&text).as_deref(), Some("KDOV ENO V29 DQO KPNE"));
}

#[test]
fn a_message_keeps_its_speed_level_and_alternates() {
    for (cruise, note) in [
        ("N0140A060", "Cruise N0140 A060. Alternate KILG, KTTN."),
        ("M082F350", "Cruise M082 F350. Alternate KILG, KTTN."),
        ("K0830S1130", "Cruise K0830 S1130. Alternate KILG, KTTN."),
        ("N0115VFR", "Cruise N0115 VFR. Alternate KILG, KTTN."),
    ] {
        let message = format!(
            "(FPL-N918SK-IG\n-C182/L-SDFGR/LB1\n-KBOS1530\n\
             -{cruise} DCT SBJ/N0150A095 V3 MXE\n-KTEB0045 KILG KTTN\n-DOF/261224)"
        );
        let read = parsed(&message);
        assert_eq!(read.tokens.join(" "), "KBOS SBJ/N0150A095 V3 MXE KTEB");
        assert_eq!(read.flight_note, note);

        let mut record = ifr_draft();
        read.flight.apply_to(&mut record);
        let sent = record.plan.to_ats_message(T0).text;
        assert!(sent.contains(&format!("-{cruise} ")), "{sent}");
        assert!(sent.contains(" KILG KTTN"), "{sent}");
    }
}

#[test]
fn an_alternate_is_never_left_out_silently() {
    let read = |names: &str, details: Option<&str>, note: &str| {
        (
            names.to_owned(),
            details.map(str::to_owned),
            note.to_owned(),
        )
    };
    assert_eq!(alternates("KTEB0045", "0"), read("", None, "No alternate."));
    assert_eq!(
        alternates("KTEB KILG", "0"),
        read("KILG", None, "Alternate KILG.")
    );
    assert_eq!(
        alternates("KTEB0045 KILG KTTN KACY", "0"),
        read(
            "KILG KTTN",
            None,
            "Alternate KILG, KTTN. Alternate not read: KACY."
        )
    );
    assert_eq!(
        alternates("KTEB0045 ZZZZ", "ALTN/MILL FIELD SBJ090015"),
        read("SBJ090015", None, "Alternate SBJ090015.")
    );
    assert_eq!(
        alternates("KTEB0045 KILG ZZZZ", "ALTN/MILL FIELD RMK/NONE"),
        read("KILG ZZZZ", Some("MILL FIELD"), "Alternate KILG, ZZZZ.")
    );
    assert_eq!(
        alternates("KTEB0045 ZZZZ ZZZZ", "ALTN/N51 4030N07415W"),
        read(
            "ZZZZ ZZZZ",
            Some("N51 4030N07415W"),
            "Alternate ZZZZ, ZZZZ."
        )
    );
}

#[test]
fn a_route_without_a_message_keeps_its_speed_and_level() {
    for text in [
        "KABE N0115A055 SBJ V3 MXE KDOV",
        "N0115A055 KABE SBJ V3 MXE KDOV",
    ] {
        let read = parsed(text);
        assert_eq!(read.tokens.join(" "), "KABE SBJ V3 MXE KDOV", "{text}");
        assert_eq!(read.flight_note, "Cruise N0115 A055.");
        assert_eq!(read.flight.alternates, None);
    }
    let without = parsed("KABE SBJ V3 MXE KDOV");
    assert_eq!(
        (without.flight.cruising_speed, without.flight_note.as_str()),
        (None, "")
    );
}

#[test]
fn a_navaid_named_to_stays_in_the_route() {
    for (text, words) in [
        ("KEWR TO KDOV", "KEWR KDOV"),
        ("KEWR DIRECT TO SBJ TO KDOV", "KEWR SBJ KDOV"),
        ("KEWR DCT TO DCT SBJ KDOV", "KEWR TO SBJ KDOV"),
        ("KEWR SBJ TO", "KEWR SBJ TO"),
        (
            "(FPL-N1-VG-C172/L-S/C-KEWR1200-N0120A055 DCT TO V3 MXE-KTEB0030-0)",
            "KEWR TO V3 MXE KTEB",
        ),
    ] {
        assert_eq!(parsed(text).tokens.join(" "), words, "{text}");
    }
}
