//! IFR departure clearances delivered over a data link.
//!
//! The model is independent of any transport: a provider turns its own message format into a
//! [`DepartureClearance`] and feeds [`ClearanceEvent`]s to a [`ClearanceDesk`], which decides what a
//! pilot may request, acknowledge, or load. Nothing here performs I/O, and nothing here changes the
//! active flight plan: an accepted route is only ever staged in the standby slot.

mod availability;
mod comparison;
mod desk;
mod error;
mod flight;
mod message;
mod phase;
mod route;
mod standby;
mod window;

#[cfg(test)]
pub(crate) mod test_clearances;
#[cfg(test)]
mod tests;

pub use availability::{ClearanceAvailability, VoiceContact};
pub use comparison::{
    AltitudeComparison, ClearanceField, ClearanceFieldChange, FiledPlanComparison, RevisionDiff,
};
pub use desk::{ClearanceDesk, ClearanceEvent, HeldClearance, PreviousClearance};
pub use error::{ClearanceError, ClearanceValueError};
pub use flight::{ClearanceFlight, PlanChange, PlanOutline};
pub(crate) use message::feet_text;
#[cfg(feature = "viewmodel")]
pub(crate) use message::zulu_text;
pub use message::{
    ClearanceLimit, ClearedRoute, DepartureClearance, ExpectAltitude, FrequencyKhz, InitialClimb,
    ReleaseRestrictions, SidAssignment, SquawkCode,
};
pub use phase::{ClearancePhase, ExpiryReason, IneligibleReason};
pub use route::{ElementChange, GrantedRoute, RouteElement};
pub use standby::load_into_standby;
pub use window::{RequestWindow, RequestWindowPolicy, WindowPosition};
