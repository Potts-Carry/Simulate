use super::{FormReading, FormTextKind, form_text_unit, read_form_text, show_form_text};

fn value(text: &str, kind: FormTextKind) -> Option<String> {
    match read_form_text(text, kind) {
        FormReading::Value(value) => Some(value),
        FormReading::Problem(_) => None,
    }
}

fn problem(text: &str, kind: FormTextKind) -> String {
    match read_form_text(text, kind) {
        FormReading::Value(value) => panic!("{text} was read as {value}"),
        FormReading::Problem(problem) => problem,
    }
}

#[test]
fn speeds_are_read_as_pilots_and_the_icao_form_write_them() {
    for (text, icao) in [
        ("N0350", "N0350"),
        ("0350", "N0350"),
        ("350", "N0350"),
        ("85", "N0085"),
        ("115 kt", "N0115"),
        ("3,700", "N3700"),
        ("K0450", "K0450"),
        ("k450", "K0450"),
        ("M084", "M084"),
        ("M84", "M084"),
        ("M.84", "M084"),
        ("m0.84", "M084"),
        ("M1.2", "M120"),
        ("M500", "M500"),
    ] {
        assert_eq!(
            value(text, FormTextKind::Speed).as_deref(),
            Some(icao),
            "{text}"
        );
    }
    for text in ["0", "M000", "M", "N", "fast", "12345", "M0084", "M.845"] {
        assert_eq!(value(text, FormTextKind::Speed), None, "{text}");
    }
    assert!(problem("3701", FormTextKind::Speed).contains("3,700"));
    assert!(problem("M501", FormTextKind::Speed).contains("M500"));
}

#[test]
fn levels_are_read_as_pilots_and_the_icao_form_write_them() {
    for (text, icao) in [
        ("A090", "A090"),
        ("90", "A090"),
        ("055", "A055"),
        ("179", "A179"),
        ("500", "F500"),
        ("5,500", "A055"),
        ("5500 ft", "A055"),
        ("500 ft", "A005"),
        ("100", "A100"),
        ("17,900", "A179"),
        ("18,000", "F180"),
        ("F190", "F190"),
        ("FL210", "F210"),
        ("fl 210", "F210"),
        ("FL050", "F050"),
        ("F085", "F085"),
        ("A190", "A190"),
        ("190", "F190"),
        ("M0230", "M0230"),
        ("S1230", "S1230"),
        ("vfr", "VFR"),
    ] {
        for kind in [FormTextKind::Level, FormTextKind::LevelOrVfrAltitude] {
            assert_eq!(value(text, kind).as_deref(), Some(icao), "{text}");
        }
    }
    for text in ["0", "5", "A5", "5,550", "F000", "A000", "M230", "high"] {
        assert_eq!(value(text, FormTextKind::Level), None, "{text}");
    }
}

#[test]
fn a_level_that_cannot_be_used_says_what_to_write() {
    let problem = |text: &str| problem(text, FormTextKind::LevelOrVfrAltitude);
    assert!(problem("F000").contains("above 0"));
    assert!(problem("A000").contains("100 ft or more"));
    assert!(problem("VFR/000").contains("as in VFR/055"));
    assert!(problem("M3049").contains("M3048"));
    assert!(problem("high").contains("a flight level, as in FL210, or VFR"));
}

#[test]
fn a_number_has_its_unit_while_it_is_typed() {
    for (text, kind, unit) in [
        ("115", FormTextKind::Speed, Some("kt")),
        ("M084", FormTextKind::Speed, None),
        ("", FormTextKind::Speed, None),
        ("5500", FormTextKind::Level, Some("ft")),
        ("5,500", FormTextKind::LevelOrVfrAltitude, Some("ft")),
        ("055", FormTextKind::Level, None),
        ("FL210", FormTextKind::Level, None),
        ("115", FormTextKind::Duration, None),
        ("4", FormTextKind::People, None),
    ] {
        assert_eq!(form_text_unit(text, kind), unit, "{text}");
    }
}

#[test]
fn only_a_plan_that_may_have_a_vfr_altitude_takes_one() {
    let kind = FormTextKind::LevelOrVfrAltitude;
    assert_eq!(value("VFR/055", kind).as_deref(), Some("VFR/055"));
    assert_eq!(value("vfr/001", kind).as_deref(), Some("VFR/001"));
    assert_eq!(value("VFR/55", kind), None);
    assert!(problem("VFR/055", FormTextKind::Level).contains("Only an IFR plan"));
}

#[test]
fn a_place_is_a_code_a_fix_a_radial_or_a_position() {
    for text in [
        "KEWR",
        "N51",
        "AL",
        "CUTOP",
        "ZZZZ",
        "4035N07425W",
        "9000S18000E",
        "SBJ001001",
        "KEWR360999",
        "CUTOP090015",
    ] {
        for kind in [FormTextKind::Departure, FormTextKind::Aerodrome] {
            assert_eq!(value(text, kind).as_deref(), Some(text));
        }
    }
    assert_eq!(
        value("kewr ", FormTextKind::Aerodrome).as_deref(),
        Some("KEWR")
    );
    assert_eq!(
        value("AFIL", FormTextKind::Departure).as_deref(),
        Some("AFIL")
    );
    assert!(problem("AFIL", FormTextKind::Aerodrome).contains("Only a departure"));
    for text in ["K", "NEWARK", "SBJ361010", "SBJ090000", "4060N07425W"] {
        assert_eq!(value(text, FormTextKind::Departure), None, "{text}");
    }
}

#[test]
fn times_and_people_are_read() {
    for (text, icao) in [
        ("1:15", "0115"),
        ("115", "0115"),
        ("0115", "0115"),
        ("12:05", "1205"),
    ] {
        assert_eq!(value(text, FormTextKind::Duration).as_deref(), Some(icao));
    }
    for text in ["1:5", "1:60", "15", "123:00", "1h15"] {
        assert_eq!(value(text, FormTextKind::Duration), None, "{text}");
    }
    for (text, icao) in [
        ("2", "2"),
        ("004", "4"),
        ("tbn", "TBN"),
        ("2 crew 5 pax", "2 CREW 5 PAX"),
        ("2\\5", "2\\5"),
    ] {
        assert_eq!(value(text, FormTextKind::People).as_deref(), Some(icao));
    }
    let long = "A".repeat(31);
    for text in ["0", "2-5", long.as_str()] {
        assert_eq!(value(text, FormTextKind::People), None, "{text}");
    }
}

#[test]
fn an_empty_text_clears_every_field() {
    for kind in [
        FormTextKind::Departure,
        FormTextKind::Aerodrome,
        FormTextKind::Speed,
        FormTextKind::Level,
        FormTextKind::Duration,
        FormTextKind::People,
        FormTextKind::Code,
        FormTextKind::Words,
    ] {
        assert_eq!(value("  ", kind).as_deref(), Some(""));
    }
    assert_eq!(value(" abc ", FormTextKind::Code).as_deref(), Some("ABC"));
    assert_eq!(value(" Abc ", FormTextKind::Words).as_deref(), Some("Abc"));
}

#[test]
fn whatever_is_shown_can_be_typed_back_in() {
    use FormTextKind::{Duration, LevelOrVfrAltitude, Speed, Words};
    for (stored, kind, text, unit) in [
        ("N0115", Speed, "115", Some("kt")),
        ("M084", Speed, "M084", None),
        ("K0450", Speed, "K0450", None),
        ("A055", LevelOrVfrAltitude, "5,500", Some("ft")),
        ("A005", LevelOrVfrAltitude, "500 ft", None),
        ("A100", LevelOrVfrAltitude, "10,000", Some("ft")),
        ("F210", LevelOrVfrAltitude, "FL210", None),
        ("M0230", LevelOrVfrAltitude, "M0230", None),
        ("VFR", LevelOrVfrAltitude, "VFR", None),
        ("VFR/055", LevelOrVfrAltitude, "VFR/055", None),
        ("0115", Duration, "1:15", None),
        ("Blue, white", Words, "Blue, white", None),
        ("", Speed, "", None),
        ("", Duration, "", None),
    ] {
        let shown = show_form_text(stored, kind);
        assert_eq!(shown.text, text);
        assert_eq!(shown.unit.as_deref(), unit);
        for typed in [&shown.text, &shown.editable] {
            assert_eq!(
                value(typed, kind).as_deref(),
                Some(stored),
                "{typed} for {stored}"
            );
        }
    }
}
