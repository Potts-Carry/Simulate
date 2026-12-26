//! A route as people and other apps write it: `KDOV ENO DCT KPNE 115kts 5500ft`.

#[cfg(test)]
mod tests;

use super::ats_route::take_cruise;
use super::is_direct;
use crate::icao::{CruisingLevel, CruisingSpeed};
use crate::plan::ImportedFlight;

const KNOTS_PER_MPH: f64 = 0.868_976;

/// Reads the words of the route without `DCT`, and the cruise that the text names. A group of Item
/// 15 is the cruise; otherwise it is the first speed and the first altitude with a unit.
///
/// A number with a unit between two points can be a limit there, so it is not taken for the cruise.
pub(super) fn read_route_text(raw: &str) -> (Vec<String>, ImportedFlight) {
    let (mut route, quantities) = split(raw);
    let length = route.len();
    let mut flight = ImportedFlight::default();
    if let Some(cruise) = take_cruise(&mut route) {
        flight.cruising_speed = Some(cruise.cruising_speed);
        flight.cruising_level = Some(cruise.cruising_level);
    }
    for (words_before, quantity) in quantities {
        let is_beside_route = words_before == 0 || words_before == length;
        if !(is_beside_route && take_quantity(&mut flight, &quantity)) {
            flight.unused.push(quantity);
        }
    }
    (route, flight)
}

/// Splits the text into the words of the route, and the numbers with units with how many of those
/// words are in front of each.
///
/// `TO` between two words says where the route goes on. It is a navaid of that name where that makes
/// no sense: at the end, and before `DCT`.
fn split(raw: &str) -> (Vec<String>, Vec<(usize, String)>) {
    let cleaned = raw
        .to_ascii_uppercase()
        .replace('→', " ")
        .replace("->", " ")
        .replace("..", " ")
        .replace([',', ';'], " ");
    let mut words = cleaned.split_whitespace().peekable();
    let mut route = Vec::new();
    let mut quantities = Vec::new();
    while let Some(word) = words.next() {
        let leads_on = words.peek().is_some_and(|next| !is_direct(next));
        if quantity(word).is_some() {
            quantities.push((route.len(), word.to_owned()));
        } else if !(is_direct(word) || (word == "TO" && leads_on)) {
            route.push(word.to_owned());
        }
    }
    (route, quantities)
}

/// The number and the unit of a word such as `115KTS`. Fixes such as `CRAFT` end like units.
fn quantity(word: &str) -> Option<(&str, &'static str)> {
    ["KTS", "KT", "MPH", "GPH", "PPH", "LPH", "FT"]
        .into_iter()
        .filter_map(|unit| Some((word.strip_suffix(unit)?, unit)))
        .find(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
}

/// Takes a speed or an altitude that a flight plan can have and that `flight` lacks.
fn take_quantity(flight: &mut ImportedFlight, word: &str) -> bool {
    let Some((number, unit)) = quantity(word) else {
        return false;
    };
    let Ok(number) = number.parse::<f64>() else {
        return false;
    };
    match unit {
        "KTS" | "KT" | "MPH" if flight.cruising_speed.is_none() => {
            let knots = if unit == "MPH" {
                number * KNOTS_PER_MPH
            } else {
                number
            };
            flight.cruising_speed = CruisingSpeed::parse(&format!("{knots:.0}")).ok();
            flight.cruising_speed.is_some()
        }
        // Item 15 holds hundreds of feet, up to three digits of them.
        "FT" if flight.cruising_level.is_none() && (100.0..100_000.0).contains(&number) => {
            flight.cruising_level = Some(CruisingLevel::from_feet(number as i32));
            true
        }
        _ => false,
    }
}
