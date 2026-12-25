//! Clearance state machine for one filed flight.

mod progress;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::clearance::flight::same_ident;
use crate::clearance::{
    ClearanceAvailability, ClearanceError, ClearanceFlight, ClearancePhase, DepartureClearance,
    GrantedRoute, PlanChange, RequestWindow, RequestWindowPolicy,
};
use crate::plan::{AirwayPoints, FlightPlanRecord};

/// What the desk knows about one flight's clearance. Belongs to one filing: refiling restarts the
/// revision numbers, so it needs a new desk.
///
/// Stores facts only. The [`ClearancePhase`] is worked out from them and the clock on demand, so
/// passing time needs no bookkeeping and cannot be missed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearanceDesk {
    /// Request window limits in force.
    policy: RequestWindowPolicy,
    /// Service at the present departure airport.
    availability: ClearanceAvailability,
    /// The flight as currently planned.
    flight: ClearanceFlight,
    /// Latest request, until a clearance answers it.
    request: Option<ClearanceRequest>,
    /// Newest clearance accepted.
    held: Option<HeldClearance>,
    /// Highest revision accepted for every flight identity this desk has held a clearance for.
    /// Outlives [`Self::held`], so renaming a flight and back cannot readmit an old revision.
    accepted: Vec<AcceptedRevision>,
}

/// A clearance together with what it was issued against.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldClearance {
    /// The clearance.
    pub clearance: DepartureClearance,
    /// The flight as it was when the clearance was requested, or when it arrived unasked.
    pub issued_for: ClearanceFlight,
    /// The route it grants. Worked out once, so that a later change of navigation data does not
    /// change what was accepted.
    pub route: GrantedRoute,
    /// When the pilot accepted it (UTC UNIX seconds).
    pub acknowledged_at_unix: Option<i64>,
    /// The revision to compare it with: the last one the pilot accepted, else the last one shown.
    pub previous: Option<PreviousClearance>,
}

/// A replaced revision, kept so the pilot can see what changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviousClearance {
    /// The replaced clearance.
    pub clearance: DepartureClearance,
    /// The flight it was issued for, which is what its "as filed" meant.
    pub issued_for: ClearanceFlight,
    /// The route it granted.
    pub route: GrantedRoute,
    /// When the pilot had accepted it (UTC UNIX seconds).
    pub acknowledged_at_unix: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClearanceRequest {
    requested_at_unix: i64,
    /// The flight the request was made for.
    flight: ClearanceFlight,
    failure: Option<RequestFailure>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequestFailure {
    reason: String,
    retryable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AcceptedRevision {
    callsign: String,
    departure: String,
    revision: u32,
}

/// Something that happened to a flight's clearance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "event",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ClearanceEvent {
    /// Time passed.
    Tick,
    /// A provider answered whether an airport offers the service.
    AvailabilityChanged {
        /// The airport asked about. An answer about an airport the flight has since left behind is
        /// ignored.
        departure: String,
        /// The answer.
        availability: ClearanceAvailability,
    },
    /// The pilot asked for a clearance. The provider must answer with
    /// [`Self::ClearanceReceived`] or [`Self::RequestFailed`], timeouts included.
    Requested,
    /// A clearance arrived, asked for or not.
    ClearanceReceived {
        /// The clearance.
        clearance: Box<DepartureClearance>,
    },
    /// The outstanding request failed.
    RequestFailed {
        /// Reason to show the pilot.
        reason: String,
        /// True when asking again may succeed.
        retryable: bool,
    },
    /// The provider confirmed the pilot's acceptance.
    Acknowledged {
        /// Revision the pilot accepted. Naming it keeps an acceptance of one revision from being
        /// taken as acceptance of another that arrived in the meantime.
        revision: u32,
    },
    /// The flight plan was edited, filed, or synchronised.
    FlightPlanChanged {
        /// The record as it is now.
        record: Box<FlightPlanRecord>,
    },
}

impl ClearanceDesk {
    /// Opens a desk for `flight`, with nothing known about its departure airport.
    #[must_use]
    pub fn new(flight: ClearanceFlight, policy: RequestWindowPolicy) -> Self {
        Self {
            policy,
            availability: ClearanceAvailability::default(),
            flight,
            request: None,
            held: None,
            accepted: Vec::new(),
        }
    }

    /// The flight as currently planned.
    #[must_use]
    pub const fn flight(&self) -> &ClearanceFlight {
        &self.flight
    }

    /// Service at the departure airport, with the voice contact.
    #[must_use]
    pub const fn availability(&self) -> &ClearanceAvailability {
        &self.availability
    }

    /// The newest accepted clearance, in whatever phase the desk is.
    #[must_use]
    pub const fn held(&self) -> Option<&HeldClearance> {
        self.held.as_ref()
    }

    /// The request window for the present departure time.
    #[must_use]
    pub fn window(&self) -> Option<RequestWindow> {
        self.flight
            .proposed_departure_unix
            .map(|departure| self.policy.around(departure))
    }

    /// Parts of the plan that no longer agree with the held clearance.
    #[must_use]
    pub fn plan_changes(&self) -> Vec<PlanChange> {
        self.held
            .as_ref()
            .map_or_else(Vec::new, |held| self.flight.changes_since(held))
    }

    /// Applies `event` at `now_unix`. `airways` resolves the route of a clearance that arrives.
    ///
    /// # Errors
    ///
    /// Returns [`ClearanceError`] when the event is refused; the desk is then as it was.
    pub fn apply(
        &self,
        event: ClearanceEvent,
        now_unix: i64,
        airways: &AirwayPoints<'_>,
    ) -> Result<Self, ClearanceError> {
        let mut next = self.clone();
        match event {
            ClearanceEvent::Tick => {}
            ClearanceEvent::AvailabilityChanged {
                departure,
                availability,
            } => next.set_availability(&departure, availability),
            ClearanceEvent::Requested => next.start_request(now_unix)?,
            ClearanceEvent::ClearanceReceived { clearance } => next.receive(*clearance, airways)?,
            ClearanceEvent::RequestFailed { reason, retryable } => {
                next.fail_request(RequestFailure { reason, retryable })?;
            }
            ClearanceEvent::Acknowledged { revision } => next.acknowledge(revision, now_unix)?,
            ClearanceEvent::FlightPlanChanged { record } => {
                next.replan(ClearanceFlight::from_record(&record));
            }
        }
        Ok(next)
    }

    /// The latest request, unless the flight has since become a different one.
    fn request_for_this_flight(&self) -> Option<&ClearanceRequest> {
        self.request
            .as_ref()
            .filter(|request| request.flight.is_same_flight(&self.flight))
    }

    fn set_availability(&mut self, departure: &str, availability: ClearanceAvailability) {
        let is_ours = self
            .flight
            .departure
            .as_deref()
            .is_some_and(|ours| same_ident(ours, departure));
        if is_ours {
            self.availability = availability;
        }
    }

    fn start_request(&mut self, now_unix: i64) -> Result<(), ClearanceError> {
        self.check_requestable(now_unix)?;
        self.request = Some(ClearanceRequest {
            requested_at_unix: now_unix,
            flight: self.flight.clone(),
            failure: None,
        });
        Ok(())
    }

    fn fail_request(&mut self, failure: RequestFailure) -> Result<(), ClearanceError> {
        match &mut self.request {
            Some(request) if request.failure.is_none() => {
                request.failure = Some(failure);
                Ok(())
            }
            _ => Err(ClearanceError::NoRequestPending),
        }
    }

    fn receive(
        &mut self,
        clearance: DepartureClearance,
        airways: &AirwayPoints<'_>,
    ) -> Result<(), ClearanceError> {
        self.flight.check_addressed(&clearance)?;
        let held = self
            .held
            .as_ref()
            .filter(|held| is_same_addressee(&held.clearance, &clearance));
        if let Some(held) = held
            && held.clearance.revision == clearance.revision
        {
            if held.clearance != clearance {
                return Err(ClearanceError::ConflictingRevision(clearance.revision));
            }
            self.request = None;
            return Ok(());
        }
        if let Some(latest) = self
            .accepted
            .iter()
            .find(|seen| seen.is_for(&clearance))
            .map(|seen| seen.revision)
            .filter(|latest| *latest > clearance.revision)
        {
            return Err(ClearanceError::StaleRevision {
                latest,
                received: clearance.revision,
            });
        }
        let previous = held.map(HeldClearance::as_previous);
        // ATC answered the plan as it was when the request went out, so an edit made while waiting
        // counts as a change since the clearance.
        let issued_for = self
            .request_for_this_flight()
            .map_or_else(|| self.flight.clone(), |request| request.flight.clone());
        self.accepted.retain(|seen| !seen.is_for(&clearance));
        self.accepted.push(AcceptedRevision {
            callsign: clearance.callsign.clone(),
            departure: clearance.departure.clone(),
            revision: clearance.revision,
        });
        self.request = None;
        self.held = Some(HeldClearance {
            route: GrantedRoute::of(&clearance, &issued_for, airways),
            clearance,
            issued_for,
            acknowledged_at_unix: None,
            previous,
        });
        Ok(())
    }

    fn acknowledge(&mut self, revision: u32, now_unix: i64) -> Result<(), ClearanceError> {
        match self.phase(now_unix) {
            ClearancePhase::Expired { .. } if self.held.is_some() => {
                return Err(ClearanceError::Expired);
            }
            ClearancePhase::Received
            | ClearancePhase::Superseded { .. }
            | ClearancePhase::Acknowledged { .. } => {}
            _ => return Err(ClearanceError::NothingToAcknowledge),
        }
        let Some(held) = &mut self.held else {
            return Err(ClearanceError::NothingToAcknowledge);
        };
        self.flight.check_addressed(&held.clearance)?;
        if held.clearance.revision != revision {
            return Err(ClearanceError::RevisionNotCurrent {
                acknowledged: revision,
                current: held.clearance.revision,
            });
        }
        held.acknowledged_at_unix.get_or_insert(now_unix);
        Ok(())
    }

    fn replan(&mut self, flight: ClearanceFlight) {
        if flight.departure != self.flight.departure {
            self.availability = ClearanceAvailability::default();
        }
        self.flight = flight;
    }
}

impl HeldClearance {
    /// This clearance as the revision a newer one is compared with. An accepted revision stays the
    /// reference until another is accepted, because that is what the pilot briefed.
    fn as_previous(&self) -> PreviousClearance {
        match &self.previous {
            Some(accepted)
                if self.acknowledged_at_unix.is_none()
                    && accepted.acknowledged_at_unix.is_some() =>
            {
                accepted.clone()
            }
            _ => PreviousClearance {
                clearance: self.clearance.clone(),
                issued_for: self.issued_for.clone(),
                route: self.route.clone(),
                acknowledged_at_unix: self.acknowledged_at_unix,
            },
        }
    }
}

impl AcceptedRevision {
    fn is_for(&self, clearance: &DepartureClearance) -> bool {
        same_ident(&self.callsign, &clearance.callsign)
            && same_ident(&self.departure, &clearance.departure)
    }
}

fn is_same_addressee(a: &DepartureClearance, b: &DepartureClearance) -> bool {
    same_ident(&a.callsign, &b.callsign) && same_ident(&a.departure, &b.departure)
}
