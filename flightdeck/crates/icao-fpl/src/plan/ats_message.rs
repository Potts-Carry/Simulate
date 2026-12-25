//! ICAO Doc 4444 ATS message text (`FPL`, Field Types 7–18, plus Field Type 19) for a flight plan.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::error::ValidationField;
use crate::icao::{
    AerodromeLocation, FlightRules, FlightType, RouteField, RouteRuleIndicator, RouteToken,
};
use crate::plan::IcaoFlightPlan;
use crate::plan::time_util::unix_to_civil;

/// Stands in for a required element the plan does not have yet. No valid Item 7–19 element looks
/// like this, so text holding a gap can never pass for a complete message.
pub const MISSING_ELEMENT: &str = "????";

/// Filed flight plan message text, with Item 19 kept apart because it is supplementary: it stays
/// with the filing unit and is not part of the `FPL` message sent to ATC.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtsFlightPlanMessage {
    /// The `(FPL-…)` message, one line per field group in the standard layout.
    pub text: String,
    /// Item 19 text (`E/0400 P/2 …`), without the leading field hyphen.
    pub supplementary: String,
    /// Required elements written as [`MISSING_ELEMENT`] because the plan has no value for them.
    pub missing: Vec<ValidationField>,
}

impl IcaoFlightPlan {
    /// Encodes this plan as an ICAO `FPL` message. An incomplete plan still encodes, with every
    /// gap marked and listed in [`AtsFlightPlanMessage::missing`].
    #[must_use]
    pub fn to_ats_message(&self, now_unix: i64) -> AtsFlightPlanMessage {
        let mut missing = Vec::new();
        let route = RouteField::parse(&self.route_raw).ok();
        let text = [
            format!(
                "(FPL-{}-{}{}",
                self.item7(&mut missing),
                self.item8_rules(route.as_ref()),
                self.flight_type.map_or("", FlightType::as_str)
            ),
            format!("-{}", self.item9_and_10(now_unix)),
            format!("-{}", self.item13(&mut missing)),
            format!("-{}", self.item15(route.as_ref(), &mut missing)),
            format!("-{}", self.item16(&mut missing)),
            format!("-{})", self.effective_field18(now_unix).format_canonical()),
        ]
        .join("\n");
        let supplementary = self.item19(&mut missing);
        AtsFlightPlanMessage {
            text,
            supplementary,
            missing,
        }
    }

    fn item7(&self, missing: &mut Vec<ValidationField>) -> String {
        let code = self.aircraft_id.item7_code();
        required(
            Some(code).filter(|c| !c.is_empty()),
            ValidationField::AircraftId,
            missing,
        )
    }

    /// `I`/`V`, or `Y`/`Z` when the route itself changes rules after an IFR or VFR first part.
    fn item8_rules(&self, route: Option<&RouteField>) -> &'static str {
        let changes_to = |target: RouteRuleIndicator| {
            route.is_some_and(|r| {
                r.tokens
                    .iter()
                    .any(|t| matches!(t, RouteToken::FlightRuleChange(ind) if *ind == target))
            })
        };
        match self.flight_rules {
            FlightRules::Ifr if changes_to(RouteRuleIndicator::Vfr) => "Y",
            FlightRules::Ifr => "I",
            FlightRules::Vfr if changes_to(RouteRuleIndicator::Ifr) => "Z",
            FlightRules::Vfr => "V",
        }
    }

    fn item9_and_10(&self, now_unix: i64) -> String {
        // Doc 4444 carries the number of aircraft only for formations.
        let count = if self.aircraft_count > 1 {
            self.aircraft_count.to_string()
        } else {
            String::new()
        };
        format!(
            "{count}{}/{}-{}/{}",
            self.aircraft_type.item9_code(),
            self.wake_turbulence.as_str(),
            self.encoded_field_10a(now_unix),
            self.encoded_field_10b()
        )
    }

    fn item13(&self, missing: &mut Vec<ValidationField>) -> String {
        let aerodrome = required(
            self.departure.as_ref().map(location_text),
            ValidationField::Departure,
            missing,
        );
        let time = required(
            self.departure_schedule
                .departure_utc_unix
                .map(|utc| unix_to_civil(utc, 0).format_hhmm()),
            ValidationField::DepartureTime,
            missing,
        );
        format!("{aerodrome}{time}")
    }

    fn item15(&self, route: Option<&RouteField>, missing: &mut Vec<ValidationField>) -> String {
        // A route that does not parse is shown as entered, so the pilot sees what is wrong with it.
        let text = route.map_or_else(
            || {
                self.route_raw
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_ascii_uppercase()
            },
            RouteField::to_filed_text,
        );
        let text = required(
            Some(text).filter(|t| !t.is_empty()),
            ValidationField::Route,
            missing,
        );
        format!(
            "{}{} {text}",
            self.cruising_speed.to_icao(),
            self.cruising_level.to_icao()
        )
    }

    fn item16(&self, missing: &mut Vec<ValidationField>) -> String {
        let mut out = required(
            self.destination.as_ref().map(location_text),
            ValidationField::Destination,
            missing,
        );
        out.push_str(&required(
            self.total_eet.map(|eet| eet.to_hhmm()),
            ValidationField::TotalEet,
            missing,
        ));
        for alternate in [&self.alternate_1, &self.alternate_2].into_iter().flatten() {
            out.push(' ');
            out.push_str(alternate.as_str());
        }
        out
    }

    fn item19(&self, missing: &mut Vec<ValidationField>) -> String {
        let sup = &self.supplementary;
        let mut parts = vec![
            format!(
                "E/{}",
                required(
                    sup.fuel_endurance.map(|e| e.to_hhmm()),
                    ValidationField::FuelEndurance,
                    missing
                )
            ),
            format!(
                "P/{}",
                required(
                    text_of(&sup.persons_on_board),
                    ValidationField::PersonsOnBoard,
                    missing
                )
            ),
        ];
        parts.extend(self.item19_equipment());
        parts.push(format!(
            "A/{}",
            required(
                text_of(sup.effective_color()),
                ValidationField::AircraftColor,
                missing
            )
        ));
        if let Some(remarks) = sup.supplemental_remarks.as_deref().and_then(text_of) {
            parts.push(format!("N/{remarks}"));
        }
        let pic = sup
            .pilot_in_command
            .clone()
            .or_else(|| self.pilot_data.format_pic());
        parts.push(format!(
            "C/{}",
            required(
                pic.as_deref().and_then(text_of),
                ValidationField::PilotName,
                missing
            )
        ));
        parts.join(" ")
    }

    fn item19_equipment(&self) -> Vec<String> {
        let sar = &self.supplementary.sar;
        let mut parts: Vec<String> = [
            ("R/", sar.emergency_radios.icao_letters()),
            ("S/", sar.survival_equipment.icao_letters()),
            ("J/", sar.jackets.icao_letters()),
        ]
        .into_iter()
        .filter(|(_, letters)| !letters.is_empty())
        .map(|(prefix, letters)| format!("{prefix}{letters}"))
        .collect();
        if let Some(d) = &sar.dinghies {
            let cover = if d.covered { " C" } else { "" };
            let color = text_of(&d.color).map_or_else(String::new, |c| format!(" {c}"));
            parts.push(format!("D/{} {}{cover}{color}", d.count, d.capacity));
        }
        parts
    }
}

fn location_text(location: &AerodromeLocation) -> String {
    location.as_str().to_owned()
}

fn text_of(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_ascii_uppercase())
}

fn required(
    value: Option<String>,
    field: ValidationField,
    missing: &mut Vec<ValidationField>,
) -> String {
    value.unwrap_or_else(|| {
        missing.push(field);
        MISSING_ELEMENT.to_owned()
    })
}
