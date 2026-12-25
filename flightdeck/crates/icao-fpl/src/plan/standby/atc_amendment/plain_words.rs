//! Tells a point that the navigation data does not have from plain language.
//!
//! `GND` and `GOOD` are spelled like points. A real point can also be missing, because it is new or
//! because the data does not reach there. Its place tells: a route has points where it goes on.

#[cfg(test)]
mod tests;

use super::phrase::{Phrase, phrase};
use crate::icao::{RouteToken, is_procedure_name};
use crate::plan::airways::{RouteData, point_name};

/// Letters of an ICAO location indicator.
const INDICATOR_LETTERS: usize = 4;

/// The names that the navigation data tells about.
pub(super) struct KnownNames<'a> {
    data: &'a dyn RouteData,
    /// Whether the data has both ends of the flight. A name that it lacks says nothing about a
    /// flight that leaves the area.
    has_flight: bool,
}

impl<'a> KnownNames<'a> {
    /// The names for a clearance of the flight between these aerodromes.
    pub(super) fn between(
        departure: Option<&str>,
        destination: Option<&str>,
        data: &'a dyn RouteData,
    ) -> Self {
        let has = |end: Option<&str>| end.is_some_and(|aerodrome| data.covers(aerodrome));
        Self {
            data,
            has_flight: has(departure) && has(destination),
        }
    }

    /// Whether `word` is plain language, although it is spelled like a point.
    ///
    /// `before` is the word of the route that it follows, and `after` is the rest of the text.
    pub(super) fn is_plain_word(&self, word: &str, before: Option<&str>, after: &[&str]) -> bool {
        if !self.has_flight || !self.is_unknown_name(word) {
            return false;
        }
        let is_led_to = before.is_some_and(|before| before == "DCT" || is_airway(before));
        // The airports are all known, so four letters more often are a word.
        let could_be_passed = word.len() != INDICATOR_LETTERS;
        !is_led_to && !(could_be_passed && self.route_goes_on(after))
    }

    /// Whether the words after a name lead on to a point that is known.
    fn route_goes_on(&self, after: &[&str]) -> bool {
        let mut rest = after;
        while let [next, others @ ..] = rest {
            rest = match phrase(rest) {
                Some((Phrase::Onward | Phrase::Connective, behind)) => behind,
                Some((said, _)) => {
                    return matches!(
                        said,
                        Phrase::Direct
                            | Phrase::RadialFix(_)
                            | Phrase::AsFiled
                            | Phrase::RestAsFiled(_)
                            | Phrase::FiledBetween
                            | Phrase::Transition(_)
                            | Phrase::Arrival(_)
                    );
                }
                None if self.is_unknown_name(next) && (2..=5).contains(&next.len()) => others,
                None => return is_airway(next) || self.is_known(next),
            };
        }
        false
    }

    fn is_known(&self, word: &str) -> bool {
        self.data.has_point(&point_name(word))
    }

    fn is_unknown_name(&self, word: &str) -> bool {
        matches!(
            RouteToken::parse(word),
            Ok(RouteToken::Identifier(name)) if !is_procedure_name(&name) && !self.is_known(&name)
        )
    }
}

pub(super) fn is_airway(word: &str) -> bool {
    matches!(
        RouteToken::parse(word),
        Ok(RouteToken::Airway(_) | RouteToken::Mtr(_))
    )
}
