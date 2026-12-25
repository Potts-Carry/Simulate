//! What the text of a flight plan says about the flight besides its route.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{AlternateRoutePlan, FlightPlanRecord, WrittenCruise};
use crate::icao::AerodromeLocation;

/// The parts of a pasted flight plan that go into the plan next to its route.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedFlight {
    /// Speed and level that the route starts with.
    #[serde(default)]
    pub cruise: Option<WrittenCruise>,
    /// The alternates of a flight plan message. `None` for text that holds only a route and so says
    /// nothing about them.
    #[serde(default)]
    pub alternates: Option<ImportedAlternates>,
}

/// The alternates that Item 16 names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedAlternates {
    /// The first and the second alternate.
    pub places: Vec<AerodromeLocation>,
    /// The words of `ALTN/` for an alternate that is written as `ZZZZ`.
    #[serde(default)]
    pub details: Option<String>,
    /// Words that name no alternate, or one more than a flight plan can have.
    #[serde(default)]
    pub unread: Vec<String>,
}

impl ImportedFlight {
    /// Puts the speed, the level and the alternates into `record`. What the text does not mention
    /// stays as planned.
    pub fn apply_to(&self, record: &mut FlightPlanRecord) {
        if let Some(cruise) = self.cruise {
            record.plan.cruising_speed = cruise.cruising_speed;
            record.plan.cruising_level = cruise.cruising_level;
        }
        let Some(alternates) = &self.alternates else {
            return;
        };
        let mut places = alternates.places.iter().cloned();
        for (alternate, route) in [
            (&mut record.plan.alternate_1, &mut record.alternate_1_route),
            (&mut record.plan.alternate_2, &mut record.alternate_2_route),
        ] {
            let place = places.next();
            // The route to another alternate does not lead to this one.
            if *alternate != place {
                *route = place.clone().map(AlternateRoutePlan::direct_to);
                *alternate = place;
            }
        }
        record.plan.field18.altn.clone_from(&alternates.details);
    }

    /// What goes into the plan next to the route, in words. Empty when there is nothing.
    #[must_use]
    pub fn note(&self) -> String {
        let mut sentences = Vec::new();
        if let Some(cruise) = self.cruise {
            sentences.push(format!(
                "Cruise {} {}.",
                cruise.cruising_speed.to_icao(),
                cruise.cruising_level.to_icao()
            ));
        }
        if let Some(alternates) = &self.alternates {
            let names: Vec<&str> = alternates
                .places
                .iter()
                .map(AerodromeLocation::as_str)
                .collect();
            sentences.push(match names.as_slice() {
                [] => "No alternate.".to_owned(),
                names => format!("Alternate {}.", names.join(", ")),
            });
            if !alternates.unread.is_empty() {
                sentences.push(format!(
                    "Alternate not read: {}.",
                    alternates.unread.join(", ")
                ));
            }
        }
        sentences.join(" ")
    }
}
