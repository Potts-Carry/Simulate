//! C-ABI entry points for the planned cruise and its Item 15 form.

use core::ffi::c_char;

use icao_fpl::{PlannedCruise, WrittenCruise};
use serde::Deserialize;

use super::super::FlightDeckByteBuffer;
use super::{json_ok, read_json};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Replanned {
    written: WrittenCruise,
    planned: PlannedCruise,
    is_altitude_chosen: bool,
}

/// What a written cruise means for planning: `{ "cruisingSpeed", "cruisingLevel" }` in,
/// `{ "knots", "altitudeFt" }` out. The altitude is `null` for a level of `VFR`.
///
/// # Safety
///
/// `written_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_planned_cruise_json(
    written_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<WrittenCruise>(written_json, "written_json") } {
        Ok(written) => json_ok(&written.planned()),
        Err(reply) => reply,
    }
}

/// Writes the planned cruise: `{ "written", "planned", "isAltitudeChosen" }` in,
/// `{ "cruisingSpeed", "cruisingLevel" }` out. A speed or level that has not changed keeps the form
/// it was written in.
///
/// # Safety
///
/// `replanned_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_write_cruise_json(
    replanned_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<Replanned>(replanned_json, "replanned_json") } {
        Ok(new) => json_ok(&new.written.replanned(new.planned, new.is_altitude_chosen)),
        Err(reply) => reply,
    }
}
