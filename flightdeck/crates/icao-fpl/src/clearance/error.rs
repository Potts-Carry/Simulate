//! Typed refusals raised while handling a departure clearance.

use thiserror::Error;

/// A clearance element that cannot be a real assignment.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ClearanceValueError {
    /// Transponder codes are four digits from 0 to 7.
    #[error("Transponder code '{0}' is not four octal digits.")]
    Squawk(String),
    /// Outside the VHF (118.000–136.992 MHz) and UHF (225.000–399.975 MHz) air bands.
    #[error("Frequency {0} kHz is outside the air bands.")]
    Frequency(u32),
}

/// Why the clearance desk refused an event or an action.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ClearanceError {
    /// The clearance is addressed to another aircraft.
    #[error("Clearance is for {received}, not {expected}. It was not accepted.")]
    CallsignMismatch {
        /// Item 7 identification of this flight.
        expected: String,
        /// Callsign in the clearance.
        received: String,
    },
    /// The clearance departs another airport.
    #[error(
        "Clearance departs {received}, but this flight departs {expected}. It was not accepted."
    )]
    DepartureMismatch {
        /// Departure of this flight (`none` when the plan has no departure).
        expected: String,
        /// Departure in the clearance.
        received: String,
    },
    /// An older revision arrived after a newer one.
    #[error("Clearance revision {received} is older than revision {latest} and was ignored.")]
    StaleRevision {
        /// Newest revision accepted so far.
        latest: u32,
        /// Revision that arrived late.
        received: u32,
    },
    /// Two different clearances carry the same revision number.
    #[error(
        "Two different clearances both claim revision {0}. Confirm the clearance with ATC by voice."
    )]
    ConflictingRevision(u32),
    /// A clearance cannot be requested in the present phase.
    #[error("{0}")]
    NotRequestable(String),
    /// A provider reported a failure without an outstanding request.
    #[error("No clearance request is outstanding.")]
    NoRequestPending,
    /// There is no clearance waiting for an acknowledgement.
    #[error("There is no clearance to acknowledge.")]
    NothingToAcknowledge,
    /// The pilot acknowledged a revision that is no longer the current one.
    #[error(
        "Revision {acknowledged} was replaced by revision {current}. Review it before accepting."
    )]
    RevisionNotCurrent {
        /// Revision named by the acknowledgement.
        acknowledged: u32,
        /// Revision now in force.
        current: u32,
    },
    /// The clearance can no longer be used.
    #[error("The clearance has expired. Contact ATC by voice.")]
    Expired,
    /// Only an acknowledged clearance may be loaded.
    #[error("Accept the clearance before loading its route.")]
    NotAcknowledged,
    /// The clearance limit cannot be a flight-plan destination.
    #[error("Clearance limit '{0}' cannot be loaded as a destination. Enter the route by hand.")]
    UnusableLimit(String),
}

impl ClearanceError {
    /// Stable machine-readable identifier.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::CallsignMismatch { .. } => "callsignMismatch",
            Self::DepartureMismatch { .. } => "departureMismatch",
            Self::StaleRevision { .. } => "staleRevision",
            Self::ConflictingRevision(_) => "conflictingRevision",
            Self::NotRequestable(_) => "notRequestable",
            Self::NoRequestPending => "noRequestPending",
            Self::NothingToAcknowledge => "nothingToAcknowledge",
            Self::RevisionNotCurrent { .. } => "revisionNotCurrent",
            Self::Expired => "expired",
            Self::NotAcknowledged => "notAcknowledged",
            Self::UnusableLimit(_) => "unusableLimit",
        }
    }
}
