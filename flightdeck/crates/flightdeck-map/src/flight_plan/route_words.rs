//! Splits route text into words, and tells which of them a route cannot hold.
//!
//! An ICAO route has no MGRS references. A pilot who types one means it, but the same letters and
//! digits in the text of a flight plan are a point on a radial, or a mistake. References written
//! with spaces are kept in one piece in both, because `AL` in `B AL 180 020` is also a navaid.

use serde::Serialize;

use crate::cifp::tokenize_route_tokens;
use crate::coords::parse_mgrs;

/// Where route text comes from, which decides how its words are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteTextSource {
    /// A pilot typed it into a route.
    Typed,
    /// It is the route of a flight plan: pasted, imported, amended by ATC or filed.
    FlightPlan,
}

/// One word of a route.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteWord {
    /// The word, or a grid reference with its spaces.
    pub text: String,
    /// Whether the word must stay without a position, whatever else it could name.
    pub is_refused: bool,
}

/// Splits what stands in a route field into the words that are added one by one.
#[must_use]
pub fn split_route_words(text: &str) -> Vec<String> {
    let words = text
        .split_whitespace()
        .map(str::to_ascii_uppercase)
        .filter(|word| word != "DCT")
        .collect();
    join_grid_references(words)
}

/// Splits route text into the words that are looked up, with airways written in one word
/// (`SBJ.V3.MXE`) taken apart.
///
/// The route of a flight plan starts with the cruising speed and level (`N0110A045`), alone or after
/// the departure. They are no point, so they are left out.
#[must_use]
pub fn read_route_words(raw: &[String], source: RouteTextSource) -> Vec<RouteWord> {
    let mut words = tokenize_route_tokens(raw);
    if source == RouteTextSource::FlightPlan
        && let Some(place) = words
            .iter()
            .take(2)
            .position(|word| is_speed_and_level(word))
    {
        words.remove(place);
    }
    join_grid_references(words)
        .into_iter()
        .map(|text| RouteWord {
            is_refused: match source {
                RouteTextSource::Typed => text.contains(' '),
                RouteTextSource::FlightPlan => holds_grid_reference(&text),
            },
            text,
        })
        .collect()
}

/// Says which words of a route have no position, and what to do about grid references.
///
/// Returns an empty text when there are none.
#[must_use]
pub fn describe_unresolved_words(words: &[String]) -> String {
    let (grid, missing): (Vec<&str>, Vec<&str>) = words
        .iter()
        .map(String::as_str)
        .partition(|word| holds_grid_reference(word));
    let (open, missing): (Vec<&str>, Vec<&str>) = missing
        .into_iter()
        .partition(|word| is_procedure_name(word));
    let mut sentences = Vec::new();
    if !missing.is_empty() {
        sentences.push(format!("Not found: {}.", missing.join(", ")));
    }
    for name in open {
        sentences.push(format!(
            "{name} does not fit the route yet. A departure needs the point after it, and an arrival the point before it and the destination."
        ));
    }
    if !grid.is_empty() {
        let (names, are) = match grid.as_slice() {
            [only] => ((*only).to_owned(), "is an MGRS reference, which has"),
            many => (many.join(", "), "are MGRS references, which have"),
        };
        sentences.push(format!(
            "{names} {are} no place in an ICAO route. Find it with the map search and add it from there."
        ));
    }
    sentences.join(" ")
}

/// Whether a word is formed like the name of a departure or an arrival (`TRUKN2`, `TEB4`).
fn is_procedure_name(word: &str) -> bool {
    word.strip_suffix(|c: char| c.is_ascii_digit())
        .is_some_and(|name| {
            (3..=5).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_uppercase())
        })
}

/// Whether a word is a cruising speed and level with nothing before them (`N0110A045`, `M082F350`).
fn is_speed_and_level(word: &str) -> bool {
    let is_group = |text: &str, letters: &[char], count: usize| {
        text.strip_prefix(letters).is_some_and(|digits| {
            digits.len() == count && digits.bytes().all(|b| b.is_ascii_digit())
        })
    };
    let speed_len = if word.starts_with('M') { 4 } else { 5 };
    word.split_at_checked(speed_len)
        .is_some_and(|(speed, level)| {
            (is_group(speed, &['N', 'K'], 4) || is_group(speed, &['M'], 3))
                && (is_group(level, &['A', 'F'], 3)
                    || is_group(level, &['S', 'M'], 4)
                    || level == "VFR")
        })
}

/// Whether a word is a grid reference, alone or with a speed, level or altitude beside it.
fn holds_grid_reference(word: &str) -> bool {
    word.contains(' ')
        || word
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|part| parse_mgrs(part).is_some())
}

/// Puts the words of each grid reference written with spaces back together.
fn join_grid_references(words: Vec<String>) -> Vec<String> {
    let mut joined = Vec::with_capacity(words.len());
    let mut rest = words.as_slice();
    while let Some(first) = rest.first() {
        let count = spaced_grid_reference_len(rest).unwrap_or(1);
        let (reference, after) = rest.split_at_checked(count).unwrap_or((rest, &[]));
        joined.push(if count == 1 {
            first.clone()
        } else {
            reference.join(" ")
        });
        rest = after;
    }
    joined
}

/// Number of words at the start of `words` that make up one grid reference.
///
/// A word of digits only is never part of a route, so letters followed by one are a reference even
/// when it has too few digits to be read.
fn spaced_grid_reference_len(words: &[String]) -> Option<usize> {
    (1..=3).find_map(|letter_words| {
        let (head, tail) = words.split_at_checked(letter_words)?;
        let square = head.concat();
        let zone_len = square.bytes().take_while(u8::is_ascii_digit).count();
        let letters = square.get(zone_len..)?;
        if zone_len > 2 || letters.len() != 3 || !letters.bytes().all(|b| b.is_ascii_uppercase()) {
            return None;
        }
        let digit_words = tail
            .iter()
            .take(2)
            .take_while(|word| word.bytes().all(|b| b.is_ascii_digit()))
            .count();
        let count = letter_words.checked_add(digit_words)?;
        let is_polar =
            letters.starts_with(['A', 'B', 'Y', 'Z']) && head.iter().map(String::len).eq([1, 2]);
        let reads = || {
            words
                .get(..count)
                .is_some_and(|all| parse_mgrs(&all.join(" ")).is_some())
        };
        (digit_words > 0 && (zone_len > 0 || is_polar || reads())).then_some(count)
    })
}

#[cfg(test)]
mod tests;
