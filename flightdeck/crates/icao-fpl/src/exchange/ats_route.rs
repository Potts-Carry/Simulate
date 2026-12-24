//! The route that an ICAO `(FPL-…)` message describes.

#[cfg(test)]
mod tests;

use super::tokenize_icao_route_text;
use crate::icao::{Field18, RouteToken};

/// Position of a field between the hyphens after `(FPL-`.
const DEPARTURE: usize = 4;
const ROUTE: usize = 5;
const DESTINATION: usize = 6;
const OTHER_INFORMATION: usize = 7;

/// Reads the words of the route from the departure to the destination, or returns `None` when `raw`
/// holds no such message.
///
/// A place without a location indicator is named by `DEP/` or `DEST/`. When that gives no position
/// either, its `ZZZZ` stays in the route, so that the pilot is told about it.
#[must_use]
pub fn ats_message_route(raw: &str) -> Option<Vec<String>> {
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
    let mut route = tokenize_icao_route_text(fields.get(ROUTE)?);
    if route.first().is_some_and(|word| is_speed_and_level(word)) {
        route.remove(0);
    }
    words.extend(route);
    words.extend(place(fields.get(DESTINATION)?, other.dest.as_deref()));
    Some(words)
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

fn is_speed_and_level(word: &str) -> bool {
    let change = RouteToken::parse(&format!("AAA/{word}"));
    matches!(change, Ok(RouteToken::SpeedLevelChange { .. }))
}
