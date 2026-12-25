//! C-ABI entry points for the departure-clearance reducer in [`icao_fpl::clearance`].
//!
//! Performs no I/O: the caller's provider talks to the service and reports what happened as events.

use core::ffi::c_char;

use flightdeck_core::FlightDeckSession;
use icao_fpl::FlightPlanRecord;
use icao_fpl::clearance::{ClearanceEvent, RequestWindowPolicy, load_into_standby};
use icao_fpl::viewmodel::ClearanceDeskState;

use super::{json_err, json_ok, read_json, route_data};
use crate::bridge::FlightDeckByteBuffer;
use crate::bridge::cifp::FlightDeckCifpDb;

/// Opens the clearance desk of a flight plan and returns its `ClearanceDeskState` JSON.
///
/// # Safety
///
/// `record_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_clearance_desk_open_json(
    record_json: *const c_char,
    now_unix: i64,
) -> FlightDeckByteBuffer {
    // SAFETY: Guaranteed by the caller.
    let record: FlightPlanRecord = match unsafe { read_json(record_json, "record_json") } {
        Ok(record) => record,
        Err(reply) => return reply,
    };
    json_ok(&ClearanceDeskState::new(
        &record,
        RequestWindowPolicy::default(),
        now_unix,
    ))
}

/// Applies one `ClearanceEvent` to a `ClearanceDeskState` and returns the next state.
///
/// `session` has the points that tell a point of the route from plain language, and may be null.
/// `airways` finds where a clearance joins the filed route between two of its points; null when no
/// navigation data is loaded.
///
/// An event the desk refuses is not an error of this call: the state comes back unchanged with
/// `rejection` set. Only malformed input returns an error envelope.
///
/// # Safety
///
/// `session` must be null or a valid [`FlightDeckSession`] pointer, and `airways` null or a live
/// pointer returned by `flightdeck_cifp_open_*`. The others must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_clearance_desk_reduce_json(
    session: *const FlightDeckSession,
    airways: *const FlightDeckCifpDb,
    state_json: *const c_char,
    event_json: *const c_char,
    now_unix: i64,
) -> FlightDeckByteBuffer {
    // SAFETY: Guaranteed by the caller.
    let state: ClearanceDeskState = match unsafe { read_json(state_json, "state_json") } {
        Ok(state) => state,
        Err(reply) => return reply,
    };
    // SAFETY: Guaranteed by the caller.
    let event: ClearanceEvent = match unsafe { read_json(event_json, "event_json") } {
        Ok(event) => event,
        Err(reply) => return reply,
    };
    // SAFETY: Guaranteed by the caller.
    let data = unsafe { route_data(session, airways, now_unix) };
    json_ok(&state.reduce(event, now_unix, &data))
}

/// Stages the accepted clearance in the standby slot of a flight plan and returns the updated
/// `FlightPlanRecord`. The active plan is not changed.
///
/// A refusal returns an error envelope with code `ClearanceError`.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_clearance_load_standby_json(
    state_json: *const c_char,
    record_json: *const c_char,
    now_unix: i64,
) -> FlightDeckByteBuffer {
    // SAFETY: Guaranteed by the caller.
    let state: ClearanceDeskState = match unsafe { read_json(state_json, "state_json") } {
        Ok(state) => state,
        Err(reply) => return reply,
    };
    // SAFETY: Guaranteed by the caller.
    let record: FlightPlanRecord = match unsafe { read_json(record_json, "record_json") } {
        Ok(record) => record,
        Err(reply) => return reply,
    };
    match load_into_standby(&state.desk, &record, now_unix) {
        Ok(loaded) => json_ok(&loaded),
        Err(refusal) => json_err("ClearanceError", refusal),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
