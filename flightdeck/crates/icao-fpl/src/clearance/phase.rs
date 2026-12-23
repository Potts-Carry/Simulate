//! What the pilot can do about a clearance at one moment.

use serde::{Deserialize, Serialize};

/// Where the flight stands in getting its clearance. Always derived from the facts in a
/// [`ClearanceDesk`](super::ClearanceDesk) and the clock, so it cannot disagree with them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ClearancePhase {
    /// This flight cannot be given a departure clearance as it is planned.
    NotEligible {
        /// What stands in the way.
        reason: IneligibleReason,
    },
    /// It is not known whether the airport offers data-link clearances.
    AvailabilityUnknown,
    /// The airport does not offer data-link clearances; use voice.
    NotOffered,
    /// The request window has not opened.
    TooEarly {
        /// When it opens (UTC UNIX seconds).
        opens_at_unix: i64,
    },
    /// A clearance may be requested.
    ReadyToRequest {
        /// When the window closes (UTC UNIX seconds).
        closes_at_unix: i64,
    },
    /// A request is outstanding.
    Requested {
        /// When it was sent (UTC UNIX seconds).
        requested_at_unix: i64,
    },
    /// A clearance has arrived and waits for the pilot.
    Received,
    /// A newer revision replaced one the pilot already had. It needs its own acknowledgement.
    Superseded {
        /// Revision it replaced.
        previous_revision: u32,
    },
    /// The pilot accepted the clearance.
    Acknowledged {
        /// When it was accepted (UTC UNIX seconds).
        acknowledged_at_unix: i64,
    },
    /// The clearance, or the chance to request one, has lapsed.
    Expired {
        /// Which limit passed.
        reason: ExpiryReason,
        /// When it passed (UTC UNIX seconds).
        expired_at_unix: i64,
    },
    /// The request failed.
    Failed {
        /// Reason given by the provider.
        reason: String,
        /// True when asking again may succeed.
        retryable: bool,
    },
}

/// Why a flight cannot be given a departure clearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IneligibleReason {
    /// Only IFR flights receive one.
    NotIfr,
    /// Flight Service does not hold the plan: it is a draft, or it was cancelled or closed.
    NotFiled,
    /// The plan has no departure airport.
    MissingDeparture,
    /// The plan has no proposed departure time.
    MissingDepartureTime,
}

/// Which limit made a clearance unusable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExpiryReason {
    /// The void time in the clearance passed.
    VoidTimePassed,
    /// The request window closed.
    WindowClosed,
}
