//! Reads clearances, PDCs, and route amendments that a pilot pastes or a data link delivers.

mod level;
mod phrase;
mod plain_words;
mod reader;
#[cfg(test)]
mod tests;
mod way;
mod words;

use serde::{Deserialize, Serialize};

use crate::icao::{AerodromeLocation, CruisingLevel};
use crate::lifecycle::FilingState;
use crate::plan::airways::RouteData;
use crate::plan::{FlightPlanRecord, IcaoFlightPlan};
use reader::Reader;

/// The flight an amendment is for. Its text leaves out what ATC already holds: `AS FILED` means
/// this route, and the airports are the ones filed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FiledFlight<'a> {
    /// Aircraft identification, which the text may be addressed to.
    pub aircraft_id: Option<String>,
    /// Departure airport.
    pub departure: Option<&'a str>,
    /// Destination airport.
    pub destination: Option<&'a str>,
    /// Item 15 route as Flight Service holds it.
    pub route: &'a str,
}

impl<'a> FiledFlight<'a> {
    /// The flight of `record`, with the route as last filed, or as planned while it is a draft.
    #[must_use]
    pub fn of(record: &'a FlightPlanRecord) -> Self {
        let filed = match &record.filing {
            FilingState::Filed(meta) => &meta.last_synced_snapshot,
            FilingState::Draft => &record.plan,
        };
        Self {
            aircraft_id: Some(record.plan.aircraft_id.item7_code()),
            departure: record
                .plan
                .departure
                .as_ref()
                .map(AerodromeLocation::as_str),
            destination: record
                .plan
                .destination
                .as_ref()
                .map(AerodromeLocation::as_str),
            route: &filed.route_raw,
        }
    }
}

/// What the text of a clearance, PDC, or reroute changes in a flight plan.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedAtcAmendment {
    /// Item 15 route; empty when the text does not mention the route.
    pub route_raw: String,
    /// Level to plan for: the one to expect, or else the one to maintain.
    #[serde(default)]
    pub cruising_level: Option<CruisingLevel>,
    /// Level to stop at on the way to a higher one.
    #[serde(default)]
    pub initial_level: Option<CruisingLevel>,
    /// Departure, when the text names another one than the flight has.
    #[serde(default)]
    pub departure: Option<String>,
    /// Destination, when the text names another one than the flight has.
    #[serde(default)]
    pub destination: Option<String>,
    /// What a flight plan has no field for, as display text: the initial level, the frequency, the
    /// transponder code.
    #[serde(default)]
    pub remarks: Vec<String>,
    /// Words that were not understood, in the order of the text.
    #[serde(default)]
    pub unread: Vec<String>,
}

impl ParsedAtcAmendment {
    /// True when the text changes nothing in a flight plan.
    #[must_use]
    pub const fn changes_nothing(&self) -> bool {
        self.route_raw.is_empty()
            && self.cruising_level.is_none()
            && self.departure.is_none()
            && self.destination.is_none()
    }

    /// `plan` with the amendment. What the text does not mention stays as planned.
    #[must_use]
    pub fn applied_to(&self, plan: &IcaoFlightPlan) -> IcaoFlightPlan {
        let mut amended = plan.clone();
        if !self.route_raw.is_empty() {
            amended.route_raw.clone_from(&self.route_raw);
        }
        if let Some(level) = self.cruising_level {
            amended.cruising_level = level;
        }
        let place = |ident: &Option<String>| AerodromeLocation::parse(ident.as_deref()?).ok();
        if let Some(departure) = place(&self.departure) {
            amended.departure = Some(departure);
        }
        if let Some(destination) = place(&self.destination) {
            amended.destination = Some(destination);
        }
        amended
    }

    /// One line for the standby slot: what the plan does not show, and what was not understood.
    #[must_use]
    pub fn note(&self) -> String {
        let mut parts = vec!["Pasted from the clipboard".to_owned()];
        parts.extend_from_slice(&self.remarks);
        parts.extend(unread_text(&self.unread));
        parts.join(" · ")
    }
}

/// `Not read: …`, or `None` when every word was understood.
pub(crate) fn unread_text(unread: &[String]) -> Option<String> {
    (!unread.is_empty()).then(|| format!("Not read: {}", unread.join(", ")))
}

/// Reads the text of a clearance, PDC, or reroute for the flight `filed`.
///
/// The route comes back in Item 15 form without the airports. A part `AS FILED` is taken from the
/// filed route, joined where the new words meet it; `data` finds that place when it lies on an
/// airway. A word that is not understood goes to [`ParsedAtcAmendment::unread`] and not into the
/// route, together with the rest of its sentence when it starts an instruction. So does a word that is
/// spelled like a point, when `data` does not know it and no route goes on there.
#[must_use]
pub fn read_atc_amendment(
    text: &str,
    filed: &FiledFlight<'_>,
    data: &dyn RouteData,
) -> ParsedAtcAmendment {
    Reader::new(filed, data).read(&words::words(text))
}
