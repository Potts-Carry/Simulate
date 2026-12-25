//! Words of a route that have no point, and how they stay in their place while the route changes.

use serde::{Deserialize, Serialize};

use super::models::{FlightPlanWaypoint, WaypointKind};

/// Departure of a flight that files its plan in the air.
const FILED_IN_THE_AIR: &str = "AFIL";
/// Aerodrome without a location indicator.
const NO_INDICATOR: &str = "ZZZZ";

/// The parts of a route text that no point stands for.
///
/// The text of a route is written from its points. These parts are written with them, because the
/// pilot or ATC put them there and nobody has taken them out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UnreadRouteText {
    /// Departure without a point: `ZZZZ`, `AFIL` or an airport that is not known.
    pub departure: Option<String>,
    /// Words of the route itself, in their order.
    pub words: Vec<UnreadRouteWord>,
    /// Destination without a point.
    pub destination: Option<String>,
}

/// One word of a route that has no point.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnreadRouteWord {
    /// The word as it is written.
    pub text: String,
    /// Id of the point it stands after, or `None` before the first point.
    #[serde(default)]
    pub after: Option<String>,
}

/// Which part of an unread text to take out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "part")]
pub enum UnreadRoutePart {
    /// The departure.
    Departure,
    /// The word at `index`.
    Word {
        /// Place in [`UnreadRouteText::words`].
        index: usize,
    },
    /// The destination.
    Destination,
}

/// A part of a route text that the pilot has to look at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnresolvedRoutePart {
    /// The word as it is written.
    pub text: String,
    /// Where it is.
    pub part: UnreadRoutePart,
}

impl UnreadRouteText {
    /// Whether every part of the route has its point.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    /// The parts that the pilot has to look at, in the order of the route.
    ///
    /// `ZZZZ`, `AFIL` and instructions such as `DCT` have no point by their nature.
    #[must_use]
    pub fn unresolved_parts(&self) -> Vec<UnresolvedRoutePart> {
        let end = |name: &Option<String>, part| {
            let name = name.clone();
            name.filter(|name| !is_aerodrome_without_point(name))
                .map(|text| UnresolvedRoutePart { text, part })
        };
        let words = self.words.iter().enumerate();
        let words = words
            .filter(|(_, word)| !is_instruction(&word.text))
            .map(|(index, word)| UnresolvedRoutePart {
                text: word.text.clone(),
                part: UnreadRoutePart::Word { index },
            });
        end(&self.departure, UnreadRoutePart::Departure)
            .into_iter()
            .chain(words)
            .chain(end(&self.destination, UnreadRoutePart::Destination))
            .collect()
    }

    /// The words of [`Self::unresolved_parts`].
    #[must_use]
    pub fn unresolved(&self) -> Vec<String> {
        let parts = self.unresolved_parts().into_iter();
        parts.map(|part| part.text).collect()
    }

    /// The words that stand after the point `id`, or before the first point.
    pub(super) fn words_after<'a>(&'a self, id: Option<&'a str>) -> impl Iterator<Item = &'a str> {
        self.words
            .iter()
            .filter(move |word| word.after.as_deref() == id)
            .map(|word| word.text.as_str())
    }

    pub(super) fn remove(&mut self, part: UnreadRoutePart) -> bool {
        match part {
            UnreadRoutePart::Departure => self.departure.take().is_some(),
            UnreadRoutePart::Destination => self.destination.take().is_some(),
            UnreadRoutePart::Word { index } if index < self.words.len() => {
                self.words.remove(index);
                true
            }
            UnreadRoutePart::Word { .. } => false,
        }
    }

    /// Lets the words after the point `old` stand after the point `new`.
    pub(super) fn follow_replacement(&mut self, old: &str, new: &str) {
        for word in &mut self.words {
            if word.after.as_deref() == Some(old) {
                word.after = Some(new.to_owned());
            }
        }
    }

    /// Keeps the parts in their place while the points change from `before` to `after`.
    ///
    /// A word whose point went stands after the point before that one. An airport that is new at
    /// either end takes the place of the one that was not known. Another route has none of the old
    /// points, and none of the old words.
    pub(super) fn follow_edit(&mut self, before: &[&str], after: &[FlightPlanWaypoint]) {
        let stays = |id: &str| after.iter().any(|point| point.id == id);
        if after.is_empty() || (!before.is_empty() && !before.iter().any(|id| stays(id))) {
            *self = Self::default();
            return;
        }
        for word in &mut self.words {
            let Some(id) = word.after.as_deref().filter(|id| !stays(id)) else {
                continue;
            };
            let place = before.iter().position(|other| *other == id).unwrap_or(0);
            let earlier = before.iter().take(place).rev().find(|id| stays(id));
            word.after = earlier.map(|id| (*id).to_owned());
        }
        let is_new_airport = |point: Option<&FlightPlanWaypoint>| {
            point.is_some_and(|point| {
                point.kind == WaypointKind::Airport && !before.contains(&point.id.as_str())
            })
        };
        if self.departure.is_some() && is_new_airport(after.first()) {
            self.departure = None;
        } else if is_new_airport(after.iter().rfind(|point| !point.is_missed_approach)) {
            self.destination = None;
        }
    }

    /// Turns the text around with the points `before`, which are still in their old order.
    ///
    /// Instructions other than `DCT` belong to the direction they were planned in, and so does a
    /// plan that is filed in the air.
    pub(super) fn turn_around(&mut self, before: &[FlightPlanWaypoint]) {
        std::mem::swap(&mut self.departure, &mut self.destination);
        self.destination
            .take_if(|name| name.eq_ignore_ascii_case(FILED_IN_THE_AIR));
        self.words.reverse();
        self.words
            .retain(|word| is_direct(&word.text) || !is_instruction(&word.text));
        for word in &mut self.words {
            let next = match word.after.as_deref() {
                None => before.first(),
                Some(id) => {
                    let mut points = before.iter().skip_while(|point| point.id != id);
                    points.next();
                    points.next()
                }
            };
            word.after = next.map(|point| point.id.clone());
        }
    }
}

fn is_aerodrome_without_point(name: &str) -> bool {
    name.eq_ignore_ascii_case(NO_INDICATOR) || name.eq_ignore_ascii_case(FILED_IN_THE_AIR)
}

fn is_direct(word: &str) -> bool {
    word.eq_ignore_ascii_case("DCT")
}

/// Whether a word tells how to fly and names no point, airway or procedure.
fn is_instruction(word: &str) -> bool {
    is_direct(word)
        || matches!(
            word,
            "VFR" | "IFR" | "GAT" | "OAT" | "IFPSTART" | "IFPSTOP" | "T"
        )
        || is_stay(word)
}

/// Whether a word is a stay on the route, such as `STAY1/0030`.
fn is_stay(word: &str) -> bool {
    word.strip_prefix("STAY")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(number, time)| {
            number.bytes().all(|b| b.is_ascii_digit())
                && time.len() == 4
                && time.bytes().all(|b| b.is_ascii_digit())
        })
}
