//! C-ABI entry points for reading route text and for saying which words have no position.

use core::ffi::c_char;

use flightdeck_core::FlightDeckSession;
use flightdeck_map::flight_plan::{
    RouteTextSource, UnreadRouteText, describe_unresolved_words, edit_route_field,
    read_route_words, route_field_text, split_route_words,
};
use flightdeck_map::navdata::search::describe_missing_station;
use flightdeck_map::route_reading::RouteReadRequest;

use super::FlightDeckByteBuffer;
use super::cifp::FlightDeckCifpDb;
use super::fpl::{json_err, json_ok, read_json, read_str};

fn text_buffer(text: String) -> FlightDeckByteBuffer {
    FlightDeckByteBuffer::from_vec(text.into_bytes())
}

/// Reads route text into the points of a route, as JSON
/// `{ waypoints, unread, unresolved, note, missingPointsNote }`.
///
/// Airways and procedures are followed in `procedures`, which is null when there are no current ones.
///
/// # Safety
///
/// `session` must be null or a valid [`FlightDeckSession`] pointer, `procedures` null or a pointer
/// that `flightdeck_cifp_open_*` returned, and `request_json` null or a valid NUL-terminated UTF-8 C
/// string with a [`RouteReadRequest`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_read_route_json(
    session: *const FlightDeckSession,
    procedures: *const FlightDeckCifpDb,
    request_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    let Some(session) = (unsafe { session.as_ref() }) else {
        return json_err("InvalidArgument", "session is null");
    };
    // SAFETY: Same contract as this function.
    let procedures = unsafe { procedures.as_ref() }.map(|inner| &inner.db);
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<RouteReadRequest>(request_json, "request_json") } {
        Ok(request) => json_ok(&session.read_route(procedures, &request)),
        Err(reply) => reply,
    }
}

/// The parts of an unread route text that the pilot has to look at, as a JSON array of
/// `{ text, part }`.
///
/// # Safety
///
/// `unread_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_unresolved_route_parts_json(
    unread_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<UnreadRouteText>(unread_json, "unread_json") } {
        Ok(unread) => json_ok(&unread.unresolved_parts()),
        Err(reply) => reply,
    }
}

/// Splits what stands in a route field into the words that are added one by one, as a JSON array.
/// A grid reference written with spaces is one word.
///
/// # Safety
///
/// `text_utf8` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_split_route_words_json(
    text_utf8: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    let text = unsafe { read_str(text_utf8) }.unwrap_or("");
    json_ok(&split_route_words(text))
}

/// Splits route text into the words that are looked up, as a JSON array of `{ text, isRefused }`.
/// A refused word has no position in this route, whatever else it could name.
///
/// `is_flight_plan` tells the route of a flight plan, pasted, imported or filed, from words that a
/// pilot types into a route.
///
/// # Safety
///
/// `words_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_read_route_words_json(
    words_json: *const c_char,
    is_flight_plan: bool,
) -> FlightDeckByteBuffer {
    let source = if is_flight_plan {
        RouteTextSource::FlightPlan
    } else {
        RouteTextSource::Typed
    };
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<Vec<String>>(words_json, "words_json") } {
        Ok(words) => json_ok(&read_route_words(&words, source)),
        Err(reply) => reply,
    }
}

/// Reads an edit of a route field that put `inserted_utf8` into it and made it `text_utf8`, as JSON
/// `{ finished, open }`: the words to read into the route now, and the text that stays.
///
/// # Safety
///
/// `text_utf8` and `inserted_utf8` must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_edit_route_field_json(
    text_utf8: *const c_char,
    inserted_utf8: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    let text = unsafe { read_str(text_utf8) }.unwrap_or("");
    // SAFETY: Same contract as this function.
    let inserted = unsafe { read_str(inserted_utf8) }.unwrap_or("");
    json_ok(&edit_route_field(text, inserted))
}

/// The text of a route field after its finished words were read: the unread words, a JSON array, and
/// the word that is still being typed.
///
/// # Safety
///
/// `unread_json` and `open_utf8` must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_route_field_text(
    unread_json: *const c_char,
    open_utf8: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    let open = unsafe { read_str(open_utf8) }.unwrap_or("");
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<Vec<String>>(unread_json, "unread_json") } {
        Ok(unread) => text_buffer(route_field_text(&unread, open)),
        Err(reply) => reply,
    }
}

/// Says which words of a route have no position, and what to do about grid references. Empty when
/// there are none.
///
/// # Safety
///
/// `words_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_describe_unresolved_words(
    words_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<Vec<String>>(words_json, "words_json") } {
        Ok(words) => text_buffer(describe_unresolved_words(&words)),
        Err(reply) => reply,
    }
}

/// Says why a point on a radial, such as `BAL180020`, has no position. Empty for other text.
///
/// # Safety
///
/// `text_utf8` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_describe_missing_station(
    text_utf8: *const c_char,
    is_navdata_current: bool,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    unsafe { read_str(text_utf8) }
        .and_then(|text| describe_missing_station(text, is_navdata_current))
        .map_or_else(FlightDeckByteBuffer::empty, text_buffer)
}
