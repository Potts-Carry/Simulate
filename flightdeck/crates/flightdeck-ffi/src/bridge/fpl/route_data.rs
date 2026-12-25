//! The navigation data that clearances are read with, from the handles of the caller.

use flightdeck_core::{ClearanceRouteData, FlightDeckSession};

use crate::bridge::cifp::FlightDeckCifpDb;

/// The points of `session` and the airways of `airways`, at `now_unix`.
///
/// # Safety
///
/// `session` must be null or a valid [`FlightDeckSession`] pointer, and `airways` null or a live
/// pointer returned by `flightdeck_cifp_open_*`. Both must stay so for `'a`.
#[allow(
    clippy::cast_precision_loss,
    reason = "UNIX seconds are far below the 53 bits of a double"
)]
pub(super) unsafe fn route_data<'a>(
    session: *const FlightDeckSession,
    airways: *const FlightDeckCifpDb,
    now_unix: i64,
) -> ClearanceRouteData<'a> {
    // SAFETY: Guaranteed by the caller.
    let session = unsafe { session.as_ref::<'a>() };
    // SAFETY: Guaranteed by the caller.
    let procedures = unsafe { airways.as_ref::<'a>() }.map(|inner| &inner.db);
    ClearanceRouteData::new(session, procedures, now_unix as f64)
}
