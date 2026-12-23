//! The parts of a flight plan a clearance is matched against.

use serde::{Deserialize, Serialize};

use crate::clearance::route::{cleared_route, elements, words};
use crate::clearance::{ClearanceError, ClearanceLimit, DepartureClearance};
use crate::icao::{AerodromeLocation, CruisingLevel, FlightRules};
use crate::lifecycle::FilingState;
use crate::plan::{FlightPlanRecord, IcaoFlightPlan};

/// Destination, route, and altitude of one version of the plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanOutline {
    /// Item 16 destination.
    pub destination: Option<String>,
    /// Item 15 route text, without the airports Items 13 and 16 already name.
    pub route: String,
    /// Item 15 cruising level in feet; `None` for a plain `VFR` level.
    pub cruise_altitude_ft: Option<u32>,
}

impl PlanOutline {
    fn of(plan: &IcaoFlightPlan) -> Self {
        let departure = plan.departure.as_ref().map(ident);
        let destination = plan.destination.as_ref().map(ident);
        let mut route = words(&plan.route_raw);
        if departure.is_some() && route.first() == departure.as_ref() {
            route.remove(0);
        }
        if destination.is_some() && route.last() == destination.as_ref() {
            route.pop();
        }
        Self {
            destination,
            route: route.join(" "),
            cruise_altitude_ft: match plan.cruising_level {
                CruisingLevel::Vfr => None,
                level => u32::try_from(level.approx_feet()).ok(),
            },
        }
    }
}

/// A flight as the clearance desk sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearanceFlight {
    /// Item 7 identification.
    pub callsign: String,
    /// Item 8 flight rules.
    pub flight_rules: FlightRules,
    /// True while Flight Service holds the plan, so that ATC has something to clear.
    pub is_filed: bool,
    /// Item 13 departure.
    pub departure: Option<String>,
    /// Item 13 proposed departure time (UTC UNIX seconds).
    pub proposed_departure_unix: Option<i64>,
    /// The plan as it stands on this device.
    pub plan: PlanOutline,
    /// The plan as Flight Service holds it, which is what "as filed" refers to. Equal to
    /// [`Self::plan`] while the plan is a draft.
    pub filed: PlanOutline,
}

/// Part of the plan that no longer agrees with a held clearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanChange {
    /// The clearance is addressed to another callsign.
    Callsign,
    /// The clearance departs another airport.
    Departure,
    /// The plan is not IFR any more.
    FlightRules,
    /// Item 16 destination was edited.
    Destination,
    /// Item 15 route was edited.
    Route,
    /// Item 15 cruising level was edited.
    CruiseAltitude,
    /// Item 13 time was edited.
    DepartureTime,
}

impl ClearanceFlight {
    /// Reads the flight out of a flight-plan record.
    #[must_use]
    pub fn from_record(record: &FlightPlanRecord) -> Self {
        let plan = PlanOutline::of(&record.plan);
        let filed = match &record.filing {
            FilingState::Filed(meta) => PlanOutline::of(&meta.last_synced_snapshot),
            FilingState::Draft => plan.clone(),
        };
        Self {
            callsign: record.plan.aircraft_id.item7_code(),
            flight_rules: record.plan.flight_rules,
            is_filed: record
                .filing
                .remote_status()
                .is_some_and(|status| !status.is_terminal()),
            departure: record.plan.departure.as_ref().map(ident),
            proposed_departure_unix: record.plan.departure_schedule.departure_utc_unix,
            plan,
            filed,
        }
    }

    /// Checks that `clearance` is addressed to this flight.
    ///
    /// # Errors
    ///
    /// Returns [`ClearanceError::CallsignMismatch`] or [`ClearanceError::DepartureMismatch`].
    pub fn check_addressed(&self, clearance: &DepartureClearance) -> Result<(), ClearanceError> {
        if !same_ident(&self.callsign, &clearance.callsign) {
            return Err(ClearanceError::CallsignMismatch {
                expected: self.callsign.clone(),
                received: clearance.callsign.clone(),
            });
        }
        let departs_here = self
            .departure
            .as_deref()
            .is_some_and(|dep| same_ident(dep, &clearance.departure));
        if !departs_here {
            return Err(ClearanceError::DepartureMismatch {
                expected: self.departure.clone().unwrap_or_else(|| "none".to_owned()),
                received: clearance.departure.clone(),
            });
        }
        Ok(())
    }

    /// True when both describe the same callsign out of the same airport.
    #[must_use]
    pub fn is_same_flight(&self, other: &Self) -> bool {
        self.callsign == other.callsign && self.departure == other.departure
    }

    /// Lists what has changed since `clearance` was received for `issued_for`.
    ///
    /// An edit that brings the plan to what was cleared is not a disagreement, so swapping the
    /// cleared route in from standby does not flag the clearance it came from.
    #[must_use]
    pub fn changes_since(
        &self,
        issued_for: &Self,
        clearance: &DepartureClearance,
    ) -> Vec<PlanChange> {
        let edited_away =
            |now_as_issued: bool, now_as_cleared: bool| !now_as_issued && !now_as_cleared;
        let route = elements(&self.plan.route);
        let limit_is_destination = matches!(
            &clearance.clearance_limit,
            ClearanceLimit::Airport { ident }
                if self.plan.destination.as_deref().is_some_and(|d| same_ident(d, ident))
        );
        [
            (
                PlanChange::Callsign,
                !same_ident(&self.callsign, &clearance.callsign),
            ),
            (
                PlanChange::Departure,
                !self
                    .departure
                    .as_deref()
                    .is_some_and(|dep| same_ident(dep, &clearance.departure)),
            ),
            (
                PlanChange::FlightRules,
                self.flight_rules != FlightRules::Ifr,
            ),
            (
                PlanChange::Destination,
                edited_away(
                    self.plan.destination == issued_for.plan.destination,
                    limit_is_destination,
                ),
            ),
            (
                PlanChange::Route,
                edited_away(
                    route == elements(&issued_for.plan.route),
                    route == elements(&cleared_route(clearance, issued_for)),
                ),
            ),
            (
                PlanChange::CruiseAltitude,
                edited_away(
                    self.plan.cruise_altitude_ft == issued_for.plan.cruise_altitude_ft,
                    self.plan.cruise_altitude_ft == clearance.cleared_altitude_ft(),
                ),
            ),
            (
                PlanChange::DepartureTime,
                edited_away(
                    self.proposed_departure_unix == issued_for.proposed_departure_unix,
                    self.proposed_departure_unix == clearance.release.edct_unix,
                ),
            ),
        ]
        .into_iter()
        .filter_map(|(change, differs)| differs.then_some(change))
        .collect()
    }
}

fn ident(location: &AerodromeLocation) -> String {
    location.as_str().to_owned()
}

/// Compares identifiers as printed, ignoring case and surrounding space.
pub(super) fn same_ident(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}
