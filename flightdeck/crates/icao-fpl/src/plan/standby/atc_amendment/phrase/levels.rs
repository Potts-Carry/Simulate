//! Phrases that say how high a flight goes, and when.

use super::super::level::level;
use super::way::{count, named_procedure, radial_fix};
use super::{Found, Phrase, Words, is_route_word, level_alone};

pub(super) fn levels<'w, 't>(words: Words<'w, 't>) -> Found<'w, 't> {
    if let Some((_, ["IS", "NOT", "AVAILABLE", rest @ ..])) = level(words) {
        return Some((Phrase::Aside, rest));
    }
    match words {
        ["CLIMB" | "CLB", "VIA", "THE", rest @ ..] | ["CLIMB" | "CLB", "VIA", rest @ ..] => {
            let (name, rest) = via(rest, "SID")?;
            let top = match rest {
                ["TO", rest @ ..] | ["EXCEPT" | "EXC", "MAINTAIN" | "MAINT", rest @ ..] => {
                    level(rest)
                }
                _ => None,
            };
            Some(match top {
                Some((top, rest)) => (Phrase::ClimbVia(name, Some(top)), rest),
                None => (Phrase::ClimbVia(name, None), rest),
            })
        }
        ["DESCEND", "VIA", "THE", rest @ ..] | ["DESCEND", "VIA", rest @ ..] => {
            let (name, rest) = via(rest, "STAR")?;
            Some((Phrase::DescendVia(name), rest))
        }
        ["EXCEPT" | "EXC", "MAINTAIN" | "MAINT", rest @ ..] => {
            let (top, rest) = level(rest)?;
            Some((Phrase::ExceptMaintain(top), rest))
        }
        ["EXPECT" | "EXP", "ROUTE", "VIA", rest @ ..]
        | ["EXPECT" | "EXP", "ROUTE", rest @ ..]
        | ["EXPECT" | "EXP", "FURTHER", "CLEARANCE", "VIA", rest @ ..] => {
            Some((Phrase::ExpectRoute, rest))
        }
        ["EXPECT" | "EXP", rest @ ..] => {
            let (expected, rest) = level(rest)?;
            let (when, rest) = when(rest);
            Some((Phrase::Expect(expected, when), rest))
        }
        ["CRUISE", rest @ ..] => {
            let (top, rest) = level(rest)?;
            Some((Phrase::Cruise(top), rest))
        }
        [
            "CLIMB" | "DESCEND",
            "TO",
            "AND",
            "MAINTAIN" | "MAINT",
            rest @ ..,
        ]
        | ["CLIMB" | "DESCEND", "AND", "MAINTAIN" | "MAINT", rest @ ..]
        | ["CLIMB" | "DESCEND", "TO", rest @ ..]
        | ["CLIMB" | "DESCEND" | "MAINTAIN" | "MAINT", rest @ ..] => {
            let (assigned, rest) = level(rest)?;
            Some((Phrase::Maintain(assigned), rest))
        }
        _ => None,
    }
}

/// What to climb or descend by: `SID` itself, or its name.
fn via<'w, 't>(words: Words<'w, 't>, kind: &str) -> Option<(Option<String>, Words<'w, 't>)> {
    match words {
        [word, rest @ ..] if *word == kind => Some((None, rest)),
        _ => named_procedure(words).map(|(name, rest)| (Some(name), rest)),
    }
}

/// When to expect a level, as display text: minutes, miles, or a point on the way.
fn when<'w, 't>(words: Words<'w, 't>) -> (Option<String>, Words<'w, 't>) {
    at_place(words)
        .or_else(|| after_a_while(words))
        .map_or((None, words), |(when, rest)| (Some(when), rest))
}

fn at_place<'w, 't>(words: Words<'w, 't>) -> Option<(String, Words<'w, 't>)> {
    let ["AT", place @ ..] = words else {
        return None;
    };
    if let Some((fix, rest)) = radial_fix(place) {
        return Some((format!("at {fix}"), rest));
    }
    let [place, rest @ ..] = place else {
        return None;
    };
    let is_time = place.len() == 4 && place.bytes().all(|b| b.is_ascii_digit());
    let is_point = is_route_word(place) && level_alone(place).is_none();
    (is_time || is_point).then(|| (format!("at {place}"), rest))
}

/// `10 MINUTES AFTER DEPARTURE`, `IN 10 MINUTES`, or `20 MILES AFTER SMYRA`.
fn after_a_while<'w, 't>(words: Words<'w, 't>) -> Option<(String, Words<'w, 't>)> {
    let (is_from_now, words) = match words {
        ["IN", rest @ ..] => (true, rest),
        _ => (false, words),
    };
    let is_unit =
        |word: &&str| matches!(*word, "MINUTES" | "MINS" | "MIN" | "MILES" | "MILE" | "NM");
    let at = words.iter().take(3).position(is_unit)?;
    let number = count(words.get(..at)?)?;
    let [unit, rest @ ..] = words.get(at..)? else {
        return None;
    };
    let unit = if unit.starts_with("MIN") { "min" } else { "NM" };
    if is_from_now {
        return Some((format!("in {number} {unit}"), rest));
    }
    let ["AFTER" | "AFT", start, rest @ ..] = rest else {
        return None;
    };
    let start = match *start {
        "DEPARTURE" | "DEP" | "DP" => "departure",
        point if is_route_word(point) => point,
        _ => return None,
    };
    Some((format!("{number} {unit} after {start}"), rest))
}
