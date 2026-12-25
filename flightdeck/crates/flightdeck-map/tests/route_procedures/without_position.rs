//! Points that a procedure names and the navigation data has no position for.

use flightdeck_map::cifp::AssembleProcedureRequest;

use crate::fixture::{IAP, database, follow, idents};

/// The points that the route gets, and what is said about the others.
#[cfg(test)]
fn left_out(before: &str, words: &str) -> (String, String) {
    let read = follow(before, words).unwrap();
    let note = read.missing_points_note.unwrap_or_default();
    (idents(&read.waypoints), note)
}

const LEAVES_ONE_OUT: &str =
    "which has no position in the navigation data. The route leaves it out.";

#[test]
fn a_named_point_without_a_position_is_told() {
    let lost = format!("SID HOLES1 goes through LOST, {LEAVES_ONE_OUT}");
    let both = "SID HOLES1 goes through LOST and GONE, which have no position in the navigation \
                data. The route leaves them out.";
    for (words, route, note) in [
        ("HOLES1 GATE", "KDDD START MID GATE", lost.as_str()),
        ("HOLES1 WEST", "KDDD START MID GATE WEST", both),
        // The flight ends the departure before the point that has no position.
        ("HOLES1 START", "KDDD START", ""),
        ("HOLES1 NORTH", "KDDD START MID GATE NORTH", &lost),
    ] {
        let expected = (route.to_owned(), note.to_owned());
        assert_eq!(left_out("KDDD", words), expected, "{words}");
    }
    // A leg without a name leads to no point that could be left out.
    assert_eq!(left_out("KAAA", "RADAR3 MXE").1, "");
}

#[test]
fn an_arrival_tells_what_lies_behind_the_point_where_it_starts() {
    let last = format!("STAR HOLES2 goes through LAST, {LEAVES_ONE_OUT}");
    let both = "STAR HOLES2 goes through LOST and LAST, which have no position in the navigation \
                data. The route leaves them out.";
    for (before, route, note) in [
        ("KAAA EAST", "KAAA EAST MEET DOWN", last.as_str()),
        ("KAAA DOWN", "KAAA DOWN", &last),
        // The route has a position for OLD, which the arrival lacks.
        ("KAAA OLD", "KAAA OLD MEET DOWN", both),
    ] {
        let expected = (route.to_owned(), note.to_owned());
        assert_eq!(left_out(before, "HOLES2 KDDD"), expected, "{before}");
    }
}

#[test]
fn an_approach_tells_what_its_flown_part_lacks() {
    let read = |is_vectors_to_final: bool, transition: Option<&str>, start: Option<&str>| {
        let assembled = database()
            .assemble_procedure(&AssembleProcedureRequest {
                airport_ident: "KDDD".to_owned(),
                kind: IAP,
                procedure_ident: "R36".to_owned(),
                runway_transition_ident: None,
                enroute_or_feeder_transition_ident: transition.map(str::to_owned),
                is_vectors_to_final,
                partial_start_fix_ident: start.map(str::to_owned),
                partial_exit_fix_ident: None,
                include_missed_approach: false,
            })
            .unwrap();
        let note = assembled.missing_points_note.unwrap_or_default();
        let names = note
            .split_once(" goes through ")
            .and_then(|(_, rest)| rest.split_once(", which"));
        (
            idents(&assembled.waypoints),
            names.map_or("", |(names, _)| names).to_owned(),
        )
    };
    for (request, route, missing) in [
        ((false, None, None), "FEED FINAL RW36", "LOST"),
        (
            (false, Some("OLD"), None),
            "FEED FINAL RW36",
            "OLD and LOST",
        ),
        (
            (false, Some("OLD"), Some("FEED")),
            "FEED FINAL RW36",
            "LOST",
        ),
        ((false, None, Some("FINAL")), "FINAL RW36", ""),
        ((true, Some("OLD"), None), "FINAL RW36", ""),
    ] {
        let (is_vectors, transition, start) = request;
        let expected = (route.to_owned(), missing.to_owned());
        assert_eq!(read(is_vectors, transition, start), expected, "{request:?}");
    }
}
