//! Works out the present phase, and what the pilot may do, from the facts on the desk.

use super::{ClearanceDesk, HeldClearance};
use crate::clearance::{
    ClearanceAvailability, ClearanceError, ClearancePhase, ExpiryReason, IneligibleReason,
    RequestWindow, WindowPosition,
};
use crate::icao::FlightRules;

impl ClearanceDesk {
    /// Where the flight stands at `now_unix`.
    #[must_use]
    pub fn phase(&self, now_unix: i64) -> ClearancePhase {
        let window_state = self
            .window()
            .map(|window| (window, window.position(now_unix)));
        if let Some(request) = self.request_for_this_flight() {
            match (&request.failure, window_state) {
                // A held clearance that still fits the plan matters more than a failed attempt to
                // replace it.
                (Some(_), _) if self.held.is_some() && self.plan_changes().is_empty() => {}
                (_, Some((window, WindowPosition::Closed))) => {
                    return ClearancePhase::Expired {
                        reason: ExpiryReason::WindowClosed,
                        expired_at_unix: window.closes_at_unix,
                    };
                }
                (Some(failure), _) => {
                    return ClearancePhase::Failed {
                        reason: failure.reason.clone(),
                        retryable: failure.retryable,
                    };
                }
                (None, _) => {
                    return ClearancePhase::Requested {
                        requested_at_unix: request.requested_at_unix,
                    };
                }
            }
        }
        if let Some(held) = &self.held {
            return self.held_phase(held, now_unix);
        }
        self.phase_before_request(window_state)
    }

    fn held_phase(&self, held: &HeldClearance, now_unix: i64) -> ClearancePhase {
        if let Some((reason, expired_at_unix)) = self
            .expiry_of(held)
            .filter(|(_, last_valid)| now_unix > *last_valid)
        {
            return ClearancePhase::Expired {
                reason,
                expired_at_unix,
            };
        }
        match (held.acknowledged_at_unix, &held.previous) {
            (Some(acknowledged_at_unix), _) => ClearancePhase::Acknowledged {
                acknowledged_at_unix,
            },
            (None, Some(previous)) => ClearancePhase::Superseded {
                previous_revision: previous.clearance.revision,
            },
            (None, None) => ClearancePhase::Received,
        }
    }

    fn phase_before_request(
        &self,
        window_state: Option<(RequestWindow, WindowPosition)>,
    ) -> ClearancePhase {
        let not_eligible = |reason| ClearancePhase::NotEligible { reason };
        if self.flight.flight_rules != FlightRules::Ifr {
            return not_eligible(IneligibleReason::NotIfr);
        }
        if self.flight.departure.is_none() {
            return not_eligible(IneligibleReason::MissingDeparture);
        }
        match (&self.availability, window_state) {
            (ClearanceAvailability::Unknown { .. }, _) => ClearancePhase::AvailabilityUnknown,
            (ClearanceAvailability::NotOffered { .. }, _) => ClearancePhase::NotOffered,
            (ClearanceAvailability::Offered { .. }, _) if !self.flight.is_filed => {
                not_eligible(IneligibleReason::NotFiled)
            }
            (ClearanceAvailability::Offered { .. }, None) => {
                not_eligible(IneligibleReason::MissingDepartureTime)
            }
            (ClearanceAvailability::Offered { .. }, Some((window, position))) => match position {
                WindowPosition::Before => ClearancePhase::TooEarly {
                    opens_at_unix: window.opens_at_unix,
                },
                WindowPosition::Open => ClearancePhase::ReadyToRequest {
                    closes_at_unix: window.closes_at_unix,
                },
                WindowPosition::Closed => ClearancePhase::Expired {
                    reason: ExpiryReason::WindowClosed,
                    expired_at_unix: window.closes_at_unix,
                },
            },
        }
    }

    /// Last second at which `held` may be used. Without a void time it lapses with the request
    /// window, counted from the latest departure time ATC or the plan gave.
    fn expiry_of(&self, held: &HeldClearance) -> Option<(ExpiryReason, i64)> {
        let release = &held.clearance.release;
        if let Some(void) = release.void_time_unix {
            return Some((ExpiryReason::VoidTimePassed, void));
        }
        [
            held.issued_for.proposed_departure_unix,
            release.edct_unix,
            release.release_time_unix,
        ]
        .into_iter()
        .flatten()
        .max()
        .map(|departure| {
            (
                ExpiryReason::WindowClosed,
                self.policy.around(departure).closes_at_unix,
            )
        })
    }

    /// Checks whether a clearance may be requested at `now_unix`.
    ///
    /// # Errors
    ///
    /// Returns [`ClearanceError::NotRequestable`] with the reason.
    pub fn check_requestable(&self, now_unix: i64) -> Result<(), ClearanceError> {
        let refuse = |why: &str| Err(ClearanceError::NotRequestable(why.to_owned()));
        if let Some(request) = self.request_for_this_flight() {
            match &request.failure {
                None => return refuse("A request is already outstanding."),
                Some(failure) if !failure.retryable => {
                    return refuse("The request was refused. Contact ATC by voice.");
                }
                Some(_) => {}
            }
        }
        if self.held.is_some() && self.plan_changes().is_empty() {
            return refuse("ATC has already answered. Contact ATC by voice for a new clearance.");
        }
        let window_state = self
            .window()
            .map(|window| (window, window.position(now_unix)));
        match self.phase_before_request(window_state) {
            ClearancePhase::ReadyToRequest { .. } => Ok(()),
            ClearancePhase::TooEarly { .. } => refuse("The request window has not opened yet."),
            ClearancePhase::Expired { .. } => {
                refuse("The request window has closed. Contact ATC by voice.")
            }
            ClearancePhase::NotOffered => refuse(
                "This app cannot get a clearance by data at this airport. Contact ATC by voice.",
            ),
            ClearancePhase::NotEligible { reason } => refuse(match reason {
                IneligibleReason::NotIfr => "Only IFR flights receive a departure clearance.",
                IneligibleReason::NotFiled => {
                    "File the flight plan first. ATC clears only a plan it holds."
                }
                IneligibleReason::MissingDeparture => "Enter a departure airport first.",
                IneligibleReason::MissingDepartureTime => "Enter a departure time first.",
            }),
            _ => refuse("It is not known yet whether this airport delivers clearances by data."),
        }
    }
}
