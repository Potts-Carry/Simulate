use super::{
    RouteTextSource, describe_unresolved_words, edit_route_field, read_route_words,
    route_field_text, split_route_words,
};

fn read(route: &str, source: RouteTextSource) -> Vec<(String, bool)> {
    let raw: Vec<String> = route.split_whitespace().map(str::to_owned).collect();
    read_route_words(&raw, source)
        .into_iter()
        .map(|word| (word.text, word.is_refused))
        .collect()
}

fn refused(route: &str, source: RouteTextSource) -> Vec<String> {
    read(route, source)
        .into_iter()
        .filter_map(|(text, is_refused)| is_refused.then_some(text))
        .collect()
}

#[test]
fn a_flight_plan_holds_no_grid_reference() {
    for reference in [
        "13TDE180020",
        "13TDE559748",
        "4QFJ123678",
        "13TDE5595174832",
        "BAL1218020020",
        "13TDE180020/N0110A045",
        "C/13TDE180020/N0110A045PLUS",
        "13TDE180020@5000",
    ] {
        let route = format!("KEWR {reference} KTEB");
        assert_eq!(refused(&route, RouteTextSource::FlightPlan), [reference]);
        assert_eq!(refused(&route, RouteTextSource::Typed), [""; 0]);
    }
}

#[test]
fn a_reference_with_spaces_stays_in_one_piece_and_names_nothing_else() {
    for reference in [
        "B AL 180 020",
        "B AL 180020",
        "13T DE 180 020",
        "13TDE 180 020",
        "13 T DE 55951 74832",
        "13T DE 45 11",
        "BAL 12180 20020",
    ] {
        let route = format!("KEWR {reference} KTEB");
        let expected = [
            ("KEWR".to_owned(), false),
            (reference.to_owned(), true),
            ("KTEB".to_owned(), false),
        ];
        assert_eq!(read(&route, RouteTextSource::Typed), expected);
        assert_eq!(read(&route, RouteTextSource::FlightPlan), expected);
        assert_eq!(split_route_words(&route), ["KEWR", reference, "KTEB"]);
    }
}

#[test]
fn icao_route_elements_are_never_refused() {
    let route = "KEWR PORTT4 SBJ/N0120A070 V3 BAL180020 BAL12180020 DCT 47N AL 4030N07415W \
                 40N074W 4030/07415 JFK180/DPK270 C/48N050W/M082F290F350 VFR STAY1/0030 IR801 \
                 40.58/-74.70 LENDY6 KJFK";
    for source in [RouteTextSource::Typed, RouteTextSource::FlightPlan] {
        let words = read(route, source);
        assert_eq!(words.len(), route.split_whitespace().count());
        assert!(words.iter().all(|(_, is_refused)| !is_refused), "{words:?}");
    }
}

#[test]
fn the_cruising_speed_and_level_at_the_start_are_no_point() {
    for group in [
        "N0110A045",
        "M082F350",
        "K0830S1190",
        "K0200M0840",
        "N0110VFR",
    ] {
        for route in [
            format!("{group} SBJ KTEB"),
            format!("KEWR {group} SBJ KTEB"),
        ] {
            let words = read(&route, RouteTextSource::FlightPlan);
            assert_eq!(words.last().map(|w| w.0.as_str()), Some("KTEB"));
            assert!(!words.iter().any(|(text, _)| text == group), "{words:?}");
            assert_eq!(words.len() + 1, route.split_whitespace().count());
        }
    }
    // Further on, it belongs to a point that is missing, which the pilot has to know.
    let late = read("KEWR SBJ N0110A045 KTEB", RouteTextSource::FlightPlan);
    assert_eq!(late.len(), 4);
    for point in ["N51", "M82", "N0110", "K0200A045X", "MXE"] {
        assert_eq!(
            read(point, RouteTextSource::FlightPlan),
            [(point.to_owned(), false)]
        );
    }
}

#[test]
fn words_of_a_route_field_leave_out_direct() {
    assert_eq!(
        split_route_words(" kewr dct sbj  n51 "),
        ["KEWR", "SBJ", "N51"]
    );
    assert_eq!(split_route_words("  "), [""; 0]);
}

#[test]
fn unresolved_words_say_what_to_do_about_a_grid_reference() {
    let words = |list: &[&str]| -> Vec<String> { list.iter().map(|w| (*w).to_owned()).collect() };
    assert_eq!(describe_unresolved_words(&[]), "");
    assert_eq!(
        describe_unresolved_words(&words(&["XYZZY", "BAL180020"])),
        "Not found: XYZZY, BAL180020."
    );
    assert_eq!(
        describe_unresolved_words(&words(&["EWR", "LHR", "KEWR"])),
        "Not found: EWR (did you mean KEWR?), LHR (did you mean EGLL?), KEWR."
    );
    let open = describe_unresolved_words(&words(&["XYZZY", "TRUKN2", "V3", "BAL18002"]));
    assert!(
        open.starts_with("Not found: XYZZY, BAL18002. V3 does not fit the route yet. An airway"),
        "{open}"
    );
    assert!(
        open.contains("TRUKN2 does not fit the route yet. A departure"),
        "{open}"
    );
    for (word, is_airway) in [
        ("J121", true),
        ("UL607", true),
        ("N51", false),
        ("T08", false),
    ] {
        let note = describe_unresolved_words(&words(&[word]));
        assert_eq!(note.contains("An airway needs"), is_airway, "{note}");
    }
    let both = describe_unresolved_words(&words(&["XYZZY", "13TDE180020"]));
    assert!(
        both.starts_with("Not found: XYZZY. 13TDE180020 is an MGRS reference"),
        "{both}"
    );
    let two = describe_unresolved_words(&words(&["13TDE180020", "B AL 180 020"]));
    assert!(
        two.starts_with("13TDE180020, B AL 180 020 are MGRS references"),
        "{two}"
    );
}

/// Types `text` letter by letter. `reads` says which words the route can take, given those before.
fn type_into_field(text: &str, reads: impl Fn(&[String]) -> Vec<String>) -> (Vec<String>, String) {
    let mut field = String::new();
    let mut taken = Vec::new();
    for letter in text.chars() {
        field.push(letter);
        let edit = edit_route_field(&field, letter.encode_utf8(&mut [0; 4]));
        field = edit.open;
        if !edit.finished.is_empty() {
            let unread = reads(&edit.finished);
            taken.extend(edit.finished.into_iter().filter(|w| !unread.contains(w)));
            field = route_field_text(&unread, &field);
        }
    }
    (taken, field)
}

#[test]
fn a_word_that_waits_is_read_with_the_next_one() {
    for waiting in ["TRUKN2", "V3", "UL607"] {
        let alone = |words: &[String]| match words {
            [only] if only == waiting => vec![only.clone()],
            _ => Vec::new(),
        };
        let (taken, field) = type_into_field(&format!("KSFO {waiting} "), alone);
        assert_eq!(
            (taken.as_slice(), field),
            (&["KSFO".to_owned()][..], format!("{waiting} "))
        );
        let (taken, field) = type_into_field(&format!("KSFO {waiting} ORRCA KDCA "), alone);
        assert_eq!(taken, ["KSFO", waiting, "ORRCA", "KDCA"]);
        assert_eq!(field, "");
    }
}

#[test]
fn the_pieces_of_a_grid_reference_are_typed_into_one() {
    let whole = |words: &[String]| match words {
        [only] if only == "13TDE180020" => Vec::new(),
        _ => words.to_vec(),
    };
    let (taken, field) = type_into_field("13T DE 180 020 ", whole);
    assert_eq!(taken, ["13TDE180020"]);
    assert_eq!(field, "");
}

#[test]
fn a_pasted_route_keeps_its_last_word_in_the_field() {
    let edit = edit_route_field("KSFO DCT TRUKN2 ORRCA", "KSFO DCT TRUKN2 ORRCA");
    assert_eq!(edit.finished, ["KSFO", "TRUKN2"]);
    assert_eq!(
        route_field_text(&["TRUKN2".to_owned()], &edit.open),
        "TRUKN2 ORRCA"
    );
    assert_eq!(edit_route_field("TRUKN2 ORRC", "").open, "TRUKN2 ORRC");
    let direct = edit_route_field("DCT ", " ");
    assert_eq!((direct.finished.len(), direct.open.as_str()), (0, ""));
    assert_eq!(edit_route_field("13T DE 180 020", " 020").finished, [""; 0]);
}
