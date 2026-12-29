use super::{CODES, LONGEST, normalize_colors, spell_out_colors, type_colors, validate_colors};

#[test]
fn colors_can_be_written_the_way_people_write_them() {
    for typed in [
        "White, blue",
        "white/blue",
        " white : blue ",
        "WHITE ; BLUE,",
        "white & blue",
        "white：blue",
    ] {
        assert_eq!(normalize_colors(typed), "WHITE:BLUE", "{typed}");
    }
    assert_eq!(normalize_colors("yellow  red tail"), "YELLOW RED TAIL");
    assert_eq!(normalize_colors(" , "), "");
}

#[test]
fn a_letter_that_cannot_be_sent_is_reported_and_not_dropped() {
    let colors = normalize_colors("weiß, blau");
    assert_eq!(colors, "WEIß:BLAU");
    let issue = validate_colors(&colors, true).unwrap();
    assert_eq!(issue.code, "invalid_aircraft_color_charset");
}

#[test]
fn empty_colors_are_a_problem_only_where_they_are_required() {
    assert!(validate_colors(" ", false).is_none());
    assert_eq!(
        validate_colors("", true).unwrap().code,
        "missing_aircraft_color"
    );
    assert!(validate_colors("WHITE:BLUE", true).is_none());
}

#[test]
fn a_field_never_shows_a_character_that_cannot_be_sent() {
    for (typed, shown) in [
        ("w;b", "W:B"),
        ("white, blue", "WHITE:BLUE"),
        ("w;;/ :b", "W:B"),
        (";b", "B"),
        ("red-tail #7!", "REDTAIL 7"),
        ("wei\u{df}", "WEI"),
        ("w\nb", "W B"),
        ("yellow  red", "YELLOW RED"),
    ] {
        assert_eq!(type_colors(typed), shown, "{typed}");
    }
    assert_eq!(type_colors(&"W:".repeat(LONGEST)).len(), LONGEST);
}

#[test]
fn colors_come_out_the_same_typed_letter_by_letter_as_pasted() {
    let written = "White, light blue; R / bk 2 tone!";
    let mut field = String::new();
    for ch in written.chars() {
        field = type_colors(&(field + &ch.to_string()));
        assert!(validate_colors(&field, false).is_none(), "{field}");
        assert!(!field.contains("::") && !field.contains("  "), "{field}");
    }
    assert_eq!(field, "WHITE:LIGHT BLUE:R:BK 2 TONE");
    assert_eq!(field, type_colors(written));
}

#[test]
fn the_space_or_colon_before_the_next_word_stays_while_typing() {
    assert_eq!(type_colors("light "), "LIGHT ");
    assert_eq!(type_colors("w:"), "W:");
    assert_eq!(normalize_colors(&type_colors("w:")), "W");
}

#[test]
fn colors_are_read_back_in_words() {
    for (colors, words) in [
        ("W:B:BK", "White, blue, black"),
        ("WHITE:BLUE", "White, blue"),
        ("OD", "Olive drab"),
        ("LIGHT BLUE:R", "Light blue, red"),
        ("W B", "W B"),
        ("W:", "White"),
        ("X:N642SP ON TAIL", "X, N642SP on tail"),
    ] {
        assert_eq!(spell_out_colors(colors).as_deref(), Some(words), "{colors}");
    }
    assert_eq!(spell_out_colors(" : "), None);
}

#[test]
fn every_contraction_can_be_sent_and_means_one_color() {
    for (code, name) in CODES {
        assert!(validate_colors(code, true).is_none(), "{code}");
        assert_eq!(CODES.iter().filter(|(other, _)| *other == code).count(), 1);
        assert_eq!(CODES.iter().filter(|(_, other)| *other == name).count(), 1);
    }
}
