//! Routes read from `FPL` messages.

use super::ats_message_route;
use crate::exchange::parse_route_text_or_url;
use crate::icao::AerodromeLocation;
use crate::plan::test_records::{T0, ifr_draft};

fn route(message: &str) -> Option<String> {
    ats_message_route(message).map(|words| words.join(" "))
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
