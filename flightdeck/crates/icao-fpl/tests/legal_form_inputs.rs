//! Every form of text that Items 13, 15 and 16 allow is accepted and sent as it was written.

use icao_fpl::exchange::parse_route_text_or_url;
use icao_fpl::icao::{AerodromeLocation, CruisingLevel, CruisingSpeed, RouteField, RouteToken};

/// Text and what it is kept as.
fn sent(route: &str) -> Result<String, String> {
    RouteField::parse(route)
        .map(|field| field.to_icao())
        .map_err(|issues| issues.iter().map(|i| i.message.clone()).collect())
}

fn is_sent_as_written(route: &str) {
    assert_eq!(sent(route).as_deref(), Ok(route));
}

#[test]
fn positions_in_degrees_and_minutes_default_to_north_and_west() {
    for (written, canonical) in [
        ("4030/7415", "4030N/7415W"),
        ("4030N/7415W", "4030N/7415W"),
        ("4030/07415", "4030N/07415W"),
        ("4030N07415W", "4030N07415W"),
        ("4030N/07415W", "4030N/07415W"),
        ("4030S/07415E", "4030S/07415E"),
        ("0000/00000", "0000N/00000W"),
        ("9000/18000", "9000N/18000W"),
        ("9000S18000E", "9000S18000E"),
        ("5959/17959", "5959N/17959W"),
    ] {
        assert_eq!(sent(written).as_deref(), Ok(canonical), "{written}");
        assert_eq!(sent(canonical).as_deref(), Ok(canonical), "{canonical}");
    }
}

#[test]
fn positions_with_optional_minutes_keep_what_was_written() {
    for point in [
        "40N074W",
        "40S074E",
        "4030N074W",
        "40N07415W",
        "4030S07415E",
        "00N000E",
        "90S180W",
        "0059N00059E",
    ] {
        is_sent_as_written(point);
    }
}

#[test]
fn points_on_a_radial_have_a_station_of_two_to_five_characters() {
    for station in ["AL", "SBJ", "KEWR", "CUTOP", "N51"] {
        for end in ["001001", "360999", "090015"] {
            let point = format!("{station}{end}");
            is_sent_as_written(&point);
            assert!(matches!(RouteToken::parse(&point), Ok(RouteToken::Frd(_))));
        }
    }
    for point in ["SBJ000010", "SBJ361010", "SBJ090000"] {
        assert!(!matches!(RouteToken::parse(point), Ok(RouteToken::Frd(_))));
    }
}

#[test]
fn airways_and_training_routes_stay_between_their_points() {
    for route in ["V3", "V34", "V433", "J8", "J80", "J121", "Q75", "T216"] {
        is_sent_as_written(&format!("SBJ {route} MXE"));
    }
    for route in ["IR80", "VR1055", "SR38", "AR206H", "AR11"] {
        is_sent_as_written(&format!("SBJ {route} MXE"));
    }
}

/// Routes from the examples of Doc 4444, Appendices 2 and 3.
#[test]
fn a_route_starts_and_ends_where_doc_4444_lets_it() {
    for route in [
        "A4 CCV R11",
        "R10 UB19 CGC UA25 DIN UR14 IBY UR1 MID",
        "LEK2B LEK UA6 FNE UA6N XMM/M078F330 UA6N PON UR10N CHW UA5 NTS DCT 4611N00412W",
        "DCT BCN1G BCN UG1 52N015W 52N035W/M082F350",
        "C/48N050W/M082F290F350 DCT 50N060W",
        "SBJ V3 MXE T",
        "SBJ/N0150F085 VFR T",
    ] {
        if route.ends_with("VFR T") {
            assert!(sent(route).is_err(), "{route}: T follows a point");
        } else {
            is_sent_as_written(route);
        }
    }
    for misplaced in [
        "T",
        "T SBJ",
        "SBJ T MXE",
        "SBJ V3 T",
        "SBJ DCT T",
        "SBJ T T",
    ] {
        assert!(sent(misplaced).is_err(), "{misplaced}");
    }
    let cut_off = RouteField::parse("SBJ V3 MXE T").unwrap();
    assert_eq!(cut_off.for_navlog_or_briefing(), "SBJ V3 MXE");
}

/// Doc 4444, Appendix 2, Item 15 c): `DCT` stands between two points that no airway joins, unless
/// both are given in coordinates, or by bearing and distance.
#[test]
fn a_filed_route_has_dct_between_the_points_that_no_airway_joins() {
    for (written, filed) in [
        ("ENO V29 BLARE MXE", "ENO V29 BLARE DCT MXE"),
        (
            "SBJ/N0150A095 MXE/N0140A075 ENO",
            "SBJ/N0150A095 DCT MXE/N0140A075 DCT ENO",
        ),
        (
            "SBJ VFR MXE STAY1/0030 ENO",
            "SBJ VFR DCT MXE STAY1/0030 DCT ENO",
        ),
        (
            "SBJ C/MXE/M082F290PLUS ENO",
            "SBJ DCT C/MXE/M082F290PLUS DCT ENO",
        ),
        ("SBJ 4030N07415W", "SBJ DCT 4030N07415W"),
        ("52N020W YQX", "52N020W DCT YQX"),
        ("SBJ JFK180/DPK230 MXE", "SBJ DCT JFK180/DPK230 DCT MXE"),
        ("N51 SBJ", "N51 DCT SBJ"),
    ] {
        let read = RouteField::parse(written).unwrap();
        assert_eq!(read.to_filed_text(), filed, "{written}");
        let again = RouteField::parse(filed).unwrap();
        assert_eq!(again.to_filed_text(), filed);
    }
    for complete in [
        "DCT",
        "DCT SBJ DCT",
        "A4 CCV R11",
        "LEK2B LEK UA6 FNE UA6N XMM/M078F330 UA6N PON UR10N CHW UA5 NTS DCT 4611N00412W",
        "BCN1G BCN UG1 52N015W 52N020W 52N030W 50N040W 49N050W DCT YQX",
        "PORTT4 SBJ V3 MXE JAIKE4",
        "SBJ090015 MXE180020 4030N07415W",
        "SBJ VR1055 MXE T",
    ] {
        let read = RouteField::parse(complete).unwrap();
        assert_eq!(read.to_filed_text(), complete);
    }
}

/// These start as a training route does.
#[test]
fn fixes_and_procedures_are_not_mistaken_for_training_routes() {
    for word in [
        "ARDEN", "IRONS", "SRANN", "VREEL", "ARNEE1", "IRONS7", "ARGAL12",
    ] {
        assert!(matches!(
            RouteToken::parse(word),
            Ok(RouteToken::Identifier(_))
        ));
        is_sent_as_written(word);
        is_sent_as_written(&format!("{word} DCT SBJ"));
        is_sent_as_written(&format!("SBJ V3 {word}"));
    }
}

#[test]
fn departures_and_arrivals_have_three_to_seven_characters() {
    let names = ["JF5", "EWR2", "ANEW5", "PORTT4", "HAYEDN3", "A1B2C3"];
    for departure in names {
        is_sent_as_written(&format!("{departure} SBJ"));
        for arrival in names {
            is_sent_as_written(&format!("{departure} SBJ V3 MXE {arrival}"));
        }
    }
}

#[test]
fn a_change_takes_every_point_speed_and_level() {
    let points = [
        "MSN",
        "KEWR",
        "SBJ090015",
        "4030N/07415W",
        "4030N07415W",
        "40N074W",
        "JFK180/DPK230",
    ];
    let speeds = ["N0150", "M084", "K0450"];
    let levels = ["A095", "F085", "F240", "M0230", "S1230", "VFR", "VFR/075"];
    for point in points {
        for speed in speeds {
            for level in levels {
                is_sent_as_written(&format!("{point}/{speed}{level}"));
            }
        }
    }
    for (written, canonical) in [
        ("MSN/0150A095", "MSN/N0150A095"),
        ("MSN/150A095", "MSN/N0150A095"),
        ("MSN/N150F240", "MSN/N0150F240"),
        ("MSN/0150095", "MSN/N0150A095"),
        ("MSN/M084350", "MSN/M084F350"),
        ("4030/07415/N0150A095", "4030N/07415W/N0150A095"),
    ] {
        assert_eq!(sent(written).as_deref(), Ok(canonical), "{written}");
    }
    for half in ["MSN/N0150", "MSN/150", "MSN/M084", "MSN/A095", "MSN/VFR"] {
        assert!(sent(half).is_err(), "{half} has only one of the two");
    }
    let route = RouteField::parse("SBJ/N0150A095 V3 4030N/07415W/M084F350").unwrap();
    assert_eq!(route.for_navlog_or_briefing(), "SBJ V3 4030N/07415W");
}

#[test]
fn speeds_and_levels_may_leave_out_their_letter() {
    for (written, icao) in [
        ("N0350", "N0350"),
        ("0350", "N0350"),
        ("350", "N0350"),
        ("N3700", "N3700"),
        ("M001", "M001"),
        ("M500", "M500"),
    ] {
        let speed = CruisingSpeed::parse(written).map(|s| s.to_icao());
        assert_eq!(speed.as_deref().ok(), Some(icao), "{written}");
    }
    for bad in ["0", "N0000", "M000", "N3701", "M501", "M84"] {
        assert!(CruisingSpeed::parse(bad).is_err(), "{bad}");
    }
    for (written, icao) in [
        ("A001", "A001"),
        ("090", "A090"),
        ("90", "A090"),
        ("A179", "A179"),
        ("A180", "A180"),
        ("A999", "A999"),
        ("F001", "F001"),
        ("F085", "F085"),
        ("F180", "F180"),
        ("190", "F190"),
        ("M0230", "M0230"),
        ("S1230", "S1230"),
        ("VFR", "VFR"),
        ("VFR/001", "VFR/001"),
    ] {
        let level = CruisingLevel::parse(written).map(|l| l.to_icao());
        assert_eq!(level.as_deref().ok(), Some(icao), "{written}");
    }
    for bad in ["A000", "000", "F000", "F85", "VFR/000", "M230"] {
        assert!(CruisingLevel::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_place_on_the_form_is_kept_as_written() {
    for place in [
        "EWR",
        "KEWR",
        "47N",
        "1G4",
        "AL",
        "CUTOP",
        "AFIL",
        "ZZZZ",
        "0000N00000E",
        "9000S18000W",
        "SBJ001001",
        "KEWR360999",
        "CUTOP090015",
    ] {
        let read = AerodromeLocation::parse(place);
        assert_eq!(read.as_ref().map(AerodromeLocation::as_str), Ok(place));
    }
}

#[test]
fn a_route_may_have_558_characters() {
    let route = ["SBJ MXE"; 70].join(" ");
    assert_eq!(route.len(), 559);
    assert!(sent(&route).is_err());
    is_sent_as_written(route.strip_suffix('E').unwrap());
    is_sent_as_written("AL");
}

#[test]
fn a_pasted_route_keeps_the_fixes_that_end_like_a_unit() {
    let route = "KAAA CRAFT ROCKT DCT NYMPH INFFT KBBB 115kts 10.5gph 5500ft";
    let pasted = parse_route_text_or_url(route).unwrap();
    assert_eq!(
        pasted.tokens,
        ["KAAA", "CRAFT", "ROCKT", "NYMPH", "INFFT", "KBBB"]
    );
}
