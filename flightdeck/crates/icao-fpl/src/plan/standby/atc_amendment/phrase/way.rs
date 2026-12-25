//! Phrases that say which way a flight goes.

use super::{
    Found, Phrase, Words, is_published_name, is_route_word, level_alone, phrase, spoken_digit,
    spoken_name,
};
use crate::plan::standby::atc_amendment::words::FILED_BETWEEN;

pub(super) fn way<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    if let Some(found) = data_link(words).or_else(|| rest_as_filed(words)) {
        return Some(found);
    }
    if let Some((fix, rest)) = radial_fix(words) {
        return Some((Phrase::RadialFix(fix), rest));
    }
    Some(match words {
        ["DIRECT" | "DCT", "TO", rest @ ..] | ["DIRECT" | "DCT", rest @ ..] => {
            (Phrase::Direct, rest)
        }
        ["AS", "FILED", rest @ ..] | ["FLIGHT", "PLANNED", "ROUTE", rest @ ..] => {
            (Phrase::AsFiled, rest)
        }
        [between, rest @ ..] if *between == FILED_BETWEEN => (Phrase::FiledBetween, rest),
        // JO 7110.65 4-4-1: `AFTER (fix) PROCEED DIRECT (fix)`.
        ["AT" | "AFTER" | "AFT", point, rest @ ..]
            if matches!(rest.first(), Some(&("CLEARED" | "PROCEED")))
                && is_route_word(point)
                && level_alone(point).is_none() =>
        {
            (Phrase::Leaving((*point).to_owned()), rest)
        }
        ["EXCEPT" | "EXC", "CHANGE", rest @ ..] | ["CHANGE", rest @ ..] => {
            let (old, rest) = old_portion(rest)?;
            (Phrase::Change(old), rest)
        }
        ["NO", "SID", rest @ ..] => (Phrase::NoDeparture, rest),
        ["DEPART", "VIA", rest @ ..] => return depart_via(rest),
        ["RADAR", "VECTORS" | "VECTOR", "TO", rest @ ..]
        | ["RADAR", "VECTORS" | "VECTOR", rest @ ..]
        | ["WHEN", "ABLE", rest @ ..]
        | ["CTC", "GND" | "GROUND" | "TWR" | "TOWER", rest @ ..] => (Phrase::Aside, rest),
        _ => return None,
    })
}

/// What a data link message says about the route that it carries to be loaded: DCIT 6.2 to 6.4.
fn data_link<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    Some(match words {
        ["CLEARED" | "CLRD" | "VIA", "ROUTE", "CLEARANCE", rest @ ..] => (Phrase::Loadable, rest),
        ["LOAD", "NEW", "ROUTE" | "RTE", "TO", _, rest @ ..]
        | ["LOAD", "NEW", "ROUTE" | "RTE", rest @ ..] => (Phrase::Label, rest),
        [
            "ROUTE",
            "TOO",
            "LONG",
            "TO",
            "DISPLAY",
            "IN",
            "TEXT",
            rest @ ..,
        ] => (Phrase::Aside, rest),
        _ => return None,
    })
}

/// `[AFTER SMYRA] REST OF ROUTE UNCHANGED`.
fn rest_as_filed<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    let (point, rest) = match words {
        ["AFTER" | "AFT", point, rest @ ..] if is_route_word(point) => {
            (Some((*point).to_owned()), rest)
        }
        _ => (None, words),
    };
    let ["REST" | "REMAINDER", "OF", rest @ ..] = rest else {
        return None;
    };
    let (["THE", rest @ ..] | rest) = rest;
    let ["ROUTE" | "RTE" | "CLEARANCE", rest @ ..] = rest else {
        return None;
    };
    let (["UNCHANGED" | "UNCHNGD", rest @ ..] | ["AS", "FILED", rest @ ..]) = rest else {
        return None;
    };
    Some((Phrase::RestAsFiled(point), rest))
}

/// `SBY 310 RADIAL 25 MILE FIX` as Item 15 writes such a point.
pub(super) fn radial_fix<'w, 't>(words: Words<'w, 't>) -> Option<(String, Words<'w, 't>)> {
    let [
        navaid,
        radial,
        "RADIAL",
        miles,
        "MILE" | "DME",
        "FIX",
        rest @ ..,
    ] = words
    else {
        return None;
    };
    let is_number = |word: &str| word.bytes().all(|b| b.is_ascii_digit());
    let fix = format!("{navaid}{radial:0>3}{miles:0>3}");
    (is_number(radial) && is_number(miles) && is_route_word(navaid) && is_route_word(&fix))
        .then_some((fix, rest))
}

/// Reads `V29 DQO TO READ` or `ROUTE TO READ`: JO 7110.65 4-2-5 and 4-3-3.
fn old_portion<'w, 't>(words: Words<'w, 't>) -> Option<(Option<Vec<String>>, Words<'w, 't>)> {
    let end = words.windows(2).position(|pair| *pair == ["TO", "READ"])?;
    let old = words.get(..end)?;
    let rest = words.get(end.saturating_add(2)..)?;
    if matches!(old, ["ROUTE" | "RTE"]) {
        return Some((None, rest));
    }
    let is_portion = !old.is_empty() && old.iter().all(|word| is_route_word(word));
    is_portion.then(|| {
        let old = old.iter().map(|word| (*word).to_owned()).collect();
        (Some(old), rest)
    })
}

/// An obstacle departure procedure. One with a name can stand in a route. The other kind is a
/// text about a runway: JO 7110.65 4-3-2.
fn depart_via<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    let (["THE", named @ ..] | named) = words;
    if let Some((Phrase::Departure(..), _)) = procedure(named) {
        return Some((Phrase::Onward, named));
    }
    let end = named.iter().position(|word| *word == "PROCEDURE")?;
    let is_one_phrase = (1..end).all(|at| {
        named
            .get(at..)
            .and_then(phrase)
            .is_none_or(|(next, _)| !next.starts_anew())
    });
    is_one_phrase.then(|| {
        let rest = named.get(end.saturating_add(1)..).unwrap_or_default();
        (Phrase::Aside, rest)
    })
}

pub(super) fn procedure<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    if let [point, "TRANSITION" | "TRANS" | "TRSN", rest @ ..] = words {
        return is_route_word(point).then(|| (Phrase::Transition((*point).to_owned()), rest));
    }
    let (name, rest) = match words {
        [name, rest @ ..] if is_published_name(name) => ((*name).to_owned(), rest),
        [stem, number, rest @ ..] => (spoken_name(stem, number)?, rest),
        _ => return None,
    };
    match rest {
        ["OBSTACLE", "DEPARTURE", "PROCEDURE", rest @ ..]
        | ["OBSTACLE", "DEPARTURE", rest @ ..]
        | ["DEPARTURE" | "DEP", rest @ ..] => {
            let (to, rest) = match rest {
                ["TO", point, rest @ ..]
                    if is_route_word(point) && level_alone(point).is_none() =>
                {
                    (Some((*point).to_owned()), rest)
                }
                _ => (None, rest),
            };
            Some((Phrase::Departure(name, to), rest))
        }
        ["ARRIVAL" | "ARR", rest @ ..] => Some((Phrase::Arrival(name), rest)),
        _ => None,
    }
}

/// The procedure behind `CLIMB VIA` or `DESCEND VIA`, which can be named without its kind.
pub(super) fn named_procedure<'w, 't>(words: Words<'w, 't>) -> Option<(String, Words<'w, 't>)> {
    match procedure(words) {
        Some((Phrase::Departure(name, None) | Phrase::Arrival(name), rest)) => Some((name, rest)),
        Some(_) => None,
        None => match words {
            [name, rest @ ..] if is_published_name(name) => Some(((*name).to_owned(), rest)),
            _ => None,
        },
    }
}

/// `10`, `TEN`, or `ONE ZERO`.
pub(super) fn count(words: &[&str]) -> Option<u16> {
    match words {
        [] => None,
        ["TEN"] => Some(10),
        _ => words
            .iter()
            .map(|word| spoken_digit(word))
            .collect::<String>()
            .parse()
            .ok(),
    }
}
