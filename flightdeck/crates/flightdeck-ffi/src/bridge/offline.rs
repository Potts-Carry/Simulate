//! C-ABI entry points for what is kept on the device for use without a connection.

use core::ffi::c_char;

use serde::Deserialize;

use crate::bridge::FlightDeckByteBuffer;
use crate::bridge::fpl::{json_ok, read_json};
use flightdeck_map::offline::{OfflineChoice, PublishedFile, find_areas, plan_offline};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfflinePlanRequest {
    choice: OfflineChoice,
    published: Vec<PublishedFile>,
    now_s: f64,
}

/// Works out the files for the chosen products and areas. The request is
/// `{"choice": {"products", "areas", "kept"}, "published": [..], "nowS": seconds since 1970}`;
/// the answer names the wanted files, what each area needs, and the files that came with an area
/// and that nothing asks for any more.
///
/// # Safety
///
/// `request_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_offline_plan_json(
    request_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<OfflinePlanRequest>(request_json, "request_json") } {
        Ok(request) => json_ok(&plan_offline(
            &request.choice,
            &request.published,
            request.now_s,
        )),
        Err(error) => error,
    }
}

#[derive(Deserialize)]
struct FindAreasRequest {
    text: String,
}

/// Finds the parts of the world that can be chosen by name. The request is `{"text": ".."}`; an
/// empty text finds all of them. The answer lists `id`, `title`, `group`, `states` and `boxes`
/// (west, south, east, north in degrees) in the order to show them.
///
/// # Safety
///
/// `request_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_offline_areas_json(
    request_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<FindAreasRequest>(request_json, "request_json") } {
        Ok(request) => json_ok(&find_areas(&request.text)),
        Err(error) => error,
    }
}
