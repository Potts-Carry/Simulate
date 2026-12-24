//! C-ABI entry point for the choice between the packs of one product and cycle.

use core::ffi::c_char;

use serde::Deserialize;

use crate::bridge::FlightDeckByteBuffer;
use crate::bridge::fpl::{json_ok, read_json};
use flightdeck_map::pack_edition::{InstalledPack, ListedPack, choose_pack};

#[derive(Default, Deserialize)]
#[serde(default)]
struct ChoosePackRequest {
    installed: Vec<InstalledPack>,
    listed: Vec<ListedPack>,
}

/// Chooses between the packs of one product and cycle. The request is
/// `{"installed": [..], "listed": [..]}`; the answer names the place in each list of the pack to
/// use and of the one to fetch, and whether old lists disagree.
///
/// # Safety
///
/// `request_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_choose_pack_json(
    request_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<ChoosePackRequest>(request_json, "request_json") } {
        Ok(request) => json_ok(&choose_pack(&request.installed, &request.listed)),
        Err(error) => error,
    }
}
