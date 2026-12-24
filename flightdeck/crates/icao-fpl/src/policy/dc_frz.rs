//! Which flight plans the Washington, DC Flight Restricted Zone (DC FRZ) keeps out of online filing.
//!
//! The zone reaches from the surface up to, but not including, FL180. FDC NOTAM 4/2565 lets a
//! flight in only to land at or leave an airport inside, with a plan given to the Flight Data Unit
//! of Washington Center. It does not let a flight pass through.

pub mod contacts;
#[cfg(test)]
mod tests;

use crate::error::{ValidationField, ValidationIssue};
use crate::icao::{AerodromeLocation, RouteToken};
use crate::plan::IcaoFlightPlan;

/// The zone is below this level.
const ZONE_TOP_FT: i32 = 18_000;
/// Airports inside the zone, by ICAO and by FAA identifier. The two-letter-prefix-free ones are
/// also navaids, so in a route they name a point and not a landing.
const ZONE_AIRPORTS: [&str; 12] = [
    "KDCA", "KADW", "KDAA", "KVKX", "KCGS", "KW32", "DCA", "ADW", "DAA", "VKX", "CGS", "W32",
];
/// A climb or descent of 3 NM for every 1,000 ft takes 54 NM to or from FL180.
const CLIMB_OR_DESCENT_NM: u32 = 60;

/// How the flown route meets the zone, as measured by a caller that has the positions of its points.
///
/// The default is a route that nobody measured. Then only the names in the plan count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DcFrzRoute {
    /// The flight starts inside the zone.
    pub departs_inside: bool,
    /// The flight ends inside the zone.
    pub arrives_inside: bool,
    /// An alternate is inside the zone.
    pub alternate_inside: bool,
    /// Distance along the route between the part over the zone and the nearer end of the flight, in
    /// whole nautical miles. `None` when the route stays outside.
    pub crossing_nm_from_end: Option<u32>,
    /// A point near the zone is not known, so the route may still enter it.
    pub incomplete: bool,
}

/// What a flight plan wants from the zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DcFrzUse {
    /// It lands at or leaves an airport inside.
    Airport,
    /// It passes through on the way to somewhere else.
    PassingThrough,
}

impl DcFrzUse {
    /// Decides for `plan`, or returns `None` when the plan has nothing to do with the zone.
    #[must_use]
    pub fn of(plan: &IcaoFlightPlan, route: DcFrzRoute) -> Option<Self> {
        let names_airport = [
            &plan.departure,
            &plan.destination,
            &plan.alternate_1,
            &plan.alternate_2,
        ]
        .into_iter()
        .flatten()
        .any(|place| is_zone_airport(place.as_str()));
        if names_airport || route.departs_inside || route.arrives_inside || route.alternate_inside {
            return Some(Self::Airport);
        }
        let enters = route.crossing_nm_from_end.is_some() || route_names_airport(plan);
        (enters && lowest_planned_ft(plan) < ZONE_TOP_FT).then_some(Self::PassingThrough)
    }

    /// Why the plan cannot be filed, amended or activated online.
    #[must_use]
    pub fn refusal(self) -> String {
        let phone = contacts::FLIGHT_DATA_UNIT.number;
        match self {
            Self::Airport => format!(
                "This flight goes into the DC Flight Restricted Zone. Give the plan to Washington Center by phone, {phone}."
            ),
            Self::PassingThrough => {
                "Flights may not pass through the DC Flight Restricted Zone. Route around it."
                    .to_owned()
            }
        }
    }
}

/// Remarks on a route that is not refused but deserves a look.
#[must_use]
pub fn dc_frz_advisories(plan: &IcaoFlightPlan, route: DcFrzRoute) -> Vec<ValidationIssue> {
    if DcFrzUse::of(plan, route).is_some() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(distance) = route
        .crossing_nm_from_end
        .filter(|nm| *nm < CLIMB_OR_DESCENT_NM)
    {
        out.push(ValidationIssue::warning(
            ValidationField::Route,
            "dc_frz_in_climb_or_descent",
            format!(
                "The route is over the DC Flight Restricted Zone {distance} NM from an end of the flight. The zone reaches up to FL180. Check the climb and the descent."
            ),
        ));
    }
    if route.incomplete {
        out.push(ValidationIssue::warning(
            ValidationField::Route,
            "dc_frz_not_checked",
            "A point of this route is not known here. Check that the route stays out of the DC Flight Restricted Zone.",
        ));
    }
    out
}

/// Whether `place` is an airport inside the zone.
pub(crate) fn is_zone_airport(place: &str) -> bool {
    ZONE_AIRPORTS.contains(&place)
}

/// Whether `place` is the airport known as `code`, with or without the leading `K`.
pub(crate) fn is_airport(place: Option<&AerodromeLocation>, code: &str) -> bool {
    place.is_some_and(|place| {
        let name = place.as_str();
        name == code || name.strip_prefix('K') == Some(code)
    })
}

fn route_names_airport(plan: &IcaoFlightPlan) -> bool {
    plan.route_raw
        .split_whitespace()
        .filter_map(|word| word.split('/').next())
        .any(|word| is_zone_airport(&word.to_ascii_uppercase()))
}

/// The lowest cruising level of the plan, with the level changes written into the route.
fn lowest_planned_ft(plan: &IcaoFlightPlan) -> i32 {
    let cruise = plan.cruising_level.approx_feet();
    plan.parsed_route()
        .map(|route| {
            route
                .tokens
                .iter()
                .filter_map(|token| match token {
                    RouteToken::SpeedLevelChange { level, .. } => Some(level.approx_feet()),
                    RouteToken::CruiseClimb { lower_level, .. } => Some(lower_level.approx_feet()),
                    _ => None,
                })
                .fold(cruise, i32::min)
        })
        .unwrap_or(cruise)
}
