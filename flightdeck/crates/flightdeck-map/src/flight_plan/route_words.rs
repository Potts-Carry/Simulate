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

/// What an edit of a route field leaves to do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RouteFieldEdit {
    /// The words the edit finished, which are read into the route now.
    pub finished: Vec<String>,
    /// The text that stays in the field.
    pub open: String,
}

/// Reads an edit of a route field that put `inserted` into it and made it `text`.
///
/// Only a space that is typed or pasted finishes words. The field can hold spaces from before, after
/// words that wait for the next one.
#[must_use]
pub fn edit_route_field(text: &str, inserted: &str) -> RouteFieldEdit {
    if !inserted.contains(char::is_whitespace) {
        return RouteFieldEdit {
            finished: Vec::new(),
            open: text.to_owned(),
        };
    }
    let mut finished = split_route_words(text);
    let open = if text.ends_with(char::is_whitespace) {
        None
    } else {
        finished.pop()
    };
    RouteFieldEdit {
        finished,
        open: open.unwrap_or_default(),
    }
}

/// The text of a route field after its finished words were read: the words that were `unread`, and
/// the `open` one that is still being typed.
///
/// A space follows a word that waits for the next one, because the pilot goes on with that. None
/// follows other words: a mistake is corrected at its end, and the pieces of a grid reference are
/// typed into one.
#[must_use]
pub fn route_field_text(unread: &[String], open: &str) -> String {
    let mut text = unread.join(" ");
    if unread
        .last()
        .is_some_and(|word| !open.is_empty() || waits_for_next_word(word))
    {
        text.push(' ');
    }
    text.push_str(open);
    text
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

/// The word, with the airport that has it as its airline code. A flight plan names airports by their
/// published designators only.
fn with_likely_airport(word: &str) -> String {
    flightbag_airports::builtin()
        .by_code(word)
        .map(|(_, airport)| airport.ids.primary.as_str())
        .filter(|designator| !designator.eq_ignore_ascii_case(word))
        .map_or_else(
            || word.to_owned(),
            |designator| format!("{word} (did you mean {designator}?)"),
        )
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
    let (procedures, missing): (Vec<&str>, Vec<&str>) = missing
        .into_iter()
        .partition(|word| is_procedure_name(word));
    let (airways, missing): (Vec<&str>, Vec<&str>) =
        missing.into_iter().partition(|word| is_airway_name(word));
    let mut sentences = Vec::new();
    if !missing.is_empty() {
        let missing: Vec<String> = missing.into_iter().map(with_likely_airport).collect();
        sentences.push(format!("Not found: {}.", missing.join(", ")));
    }
    for name in airways {
        sentences.push(format!(
            "{name} does not fit the route yet. An airway needs the point before it and the point after it. Two airways that meet more than once need the point where the route changes over."
        ));
    }
    for name in procedures {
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

/// Whether a word is formed like an airway (`V3`, `J121`, `UL607`).
///
/// One letter with two digits is also an airport (`N51`), so only the letters of the airways of the
/// United States count there.
fn is_airway_name(word: &str) -> bool {
    let digits = word.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let letters = word.strip_suffix(digits).unwrap_or_default();
    digits.bytes().all(|b| b.is_ascii_digit())
        && match digits.len() {
            1 | 2 => matches!(letters, "V" | "J" | "Q"),
            3 => letters.len() == 1 || (letters.len() == 2 && letters.starts_with('U')),
            _ => false,
        }
}

/// Whether a word says how to get to the next one: a departure, an arrival or an airway.
///
/// The pieces of a grid reference start with digits or have none.
fn waits_for_next_word(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_uppercase())
        && word.ends_with(|c: char| c.is_ascii_digit())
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
