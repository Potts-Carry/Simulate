//! The route that an ICAO `(FPL-…)` message describes, with its speed, level and alternates.

#[cfg(test)]
mod tests;

use super::item_15_words;
use crate::icao::{AerodromeLocation, Field18};
use crate::plan::{ImportedAlternates, ImportedFlight, WrittenCruise};

/// Position of a field between the hyphens after `(FPL-`.
const DEPARTURE: usize = 4;
const ROUTE: usize = 5;
const DESTINATION: usize = 6;
const OTHER_INFORMATION: usize = 7;

/// How many alternates Item 16 can hold.
const MAX_ALTERNATES: usize = 2;

/// Reads the words of the route from the departure to the destination, and what else the message
/// says about the flight. Returns `None` when `raw` holds no such message.
///
/// A place without a location indicator is named by `DEP/`, `DEST/` or `ALTN/`. When that gives no
/// position either, its `ZZZZ` stays, so that the pilot is told about it.
#[must_use]
pub fn read_ats_message(raw: &str) -> Option<(Vec<String>, ImportedFlight)> {
    let upper = raw.to_ascii_uppercase();
    let (_, message) = upper.split_once("(FPL-")?;
    let message = message
        .split_once(')')
        .map_or(message, |(inside, _)| inside);
    let fields: Vec<&str> = message.split('-').map(str::trim).collect();

    let other = fields.get(OTHER_INFORMATION..).unwrap_or_default();
    let other = Field18::parse(&other.join("-"));
    let mut words: Vec<String> = place(fields.get(DEPARTURE)?, other.dep.as_deref())
        .into_iter()
        .collect();
    words.extend(item_15_words(fields.get(ROUTE)?));
    let destination = fields.get(DESTINATION)?;
    words.extend(place(destination, other.dest.as_deref()));
    let cruise = take_cruise(&mut words);
    let flight = ImportedFlight {
        cruising_speed: cruise.map(|cruise| cruise.cruising_speed),
        cruising_level: cruise.map(|cruise| cruise.cruising_level),
        alternates: Some(alternates(destination, other.altn.as_deref())),
        unused: Vec::new(),
    };
    Some((words, flight))
}

/// Takes the cruising speed and level out of the words of a route, which starts with them, alone or
/// after the departure.
pub(super) fn take_cruise(words: &mut Vec<String>) -> Option<WrittenCruise> {
    let (at, cruise) = words
        .iter()
        .take(2)
        .enumerate()
        .find_map(|(at, word)| Some((at, WrittenCruise::parse(word)?)))?;
    words.remove(at);
    Some(cruise)
}

/// The place that starts `field`. A plan filed in flight has no place of departure.
fn place(field: &str, details: Option<&str>) -> Option<String> {
    let indicator = field.get(..4)?;
    match indicator {
        "AFIL" => None,
        "ZZZZ" => Some(details.and_then(position).unwrap_or(indicator).to_owned()),
        _ => Some(indicator.to_owned()),
    }
}

/// The alternates after the destination and the time en route.
fn alternates(destination: &str, details: Option<&str>) -> ImportedAlternates {
    let mut words = destination.get(4..).unwrap_or_default().split_whitespace();
    let mut read = ImportedAlternates::default();
    let is_time = |word: &&str| word.bytes().all(|b| b.is_ascii_digit());
    let first = words.next().filter(|word| !is_time(word));
    for word in first.into_iter().chain(words) {
        match AerodromeLocation::parse(word) {
            Ok(place) if read.places.len() < MAX_ALTERNATES => read.places.push(place),
            _ => read.unread.push(word.to_owned()),
        }
    }
    let position = details
        .and_then(position)
        .and_then(|word| AerodromeLocation::parse(word).ok());
    let mut unnamed = read
        .places
        .iter_mut()
        .filter(|place| **place == AerodromeLocation::Zzzz);
    match (unnamed.next(), unnamed.next(), position) {
        (Some(only), None, Some(position)) => *only = position,
        // `ALTN/` does not tell which of its words belong to which of two places.
        (Some(_), ..) => read.details = details.map(str::to_owned),
        (None, ..) => {}
    }
    read
}

/// The word of `details` that gives a position: the only word, or else the first one long enough
/// for coordinates or a bearing and distance.
fn position(details: &str) -> Option<&str> {
    let mut words = details.split_whitespace();
    let first = words.next()?;
    if words.next().is_none() {
        return Some(first);
    }
    details
        .split_whitespace()
        .find(|word| word.len() >= 7 && word.bytes().any(|b| b.is_ascii_digit()))
}
