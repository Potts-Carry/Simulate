//! C-ABI entry point for the filing transmission preview. Exists only in staging libraries.

use core::ffi::c_char;

use icao_fpl::protocol::preview::preview_transmission;
use icao_fpl::{AuthSessionGate, FilingCommand};

use super::frz::policy_for;
use super::{json_err, json_ok, read_json, read_optional_json};
use crate::bridge::FlightDeckByteBuffer;

/// Returns the `TransmissionPreview` JSON of a filing command: the relay request, the ICAO message
/// text, and what blocks it. Sends nothing and works signed out.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_transmission_preview_json(
    command_json: *const c_char,
    auth_gate_json: *const c_char,
    route_geometry_json: *const c_char,
    now_unix: i64,
) -> FlightDeckByteBuffer {
    // SAFETY: Guaranteed by the caller.
    let command: FilingCommand = match unsafe { read_json(command_json, "command_json") } {
        Ok(command) => command,
        Err(reply) => return reply,
    };
    // SAFETY: Guaranteed by the caller.
    let auth_gate: AuthSessionGate = match unsafe { read_json(auth_gate_json, "auth_gate_json") } {
        Ok(gate) => gate,
        Err(reply) => return reply,
    };
    // SAFETY: Guaranteed by the caller.
    let geometry = match unsafe { read_optional_json(route_geometry_json, "route_geometry_json") } {
        Ok(geometry) => geometry,
        Err(reply) => return reply,
    };
    match policy_for(&command, geometry.as_ref()) {
        Ok(policy) => json_ok(&preview_transmission(
            &command, &auth_gate, &policy, now_unix,
        )),
        Err(refusal) => json_err("ProtocolError", refusal),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
