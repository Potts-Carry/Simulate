//! Flight planning entry points: what to download, handing it over, and evaluating a plan.

use core::ffi::c_char;
use core::slice;

use flightdeck_core::{FlightDeckSession, PlanningSnapshot};
use flightdeck_planning::barbs::BarbQuery;
use flightdeck_planning::cruising::FlightRules;
use flightdeck_planning::desk::{PlanInput, PlanningProduct};
use flightdeck_planning::sources::{
    FlightWeatherQuery, WxOrigin, flight_weather, parse_radar_frames, radar_frames_request,
    radar_tile_request,
};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IntoDeserializer, value};
use serde_json::json;

use super::FlightDeckByteBuffer;
use super::fpl::{json_err, json_ok, read_str};

/// Reads a JSON argument, or gives the error to return.
unsafe fn read_json<T: DeserializeOwned>(ptr: *const c_char) -> Result<T, FlightDeckByteBuffer> {
    // SAFETY: Caller guarantees `ptr` is null or a valid NUL-terminated UTF-8 string.
    let text = unsafe { read_str(ptr) }
        .ok_or_else(|| json_err("InvalidArgument", "argument is null or invalid UTF-8"))?;
    serde_json::from_str(text).map_err(|error| json_err("InvalidJson", error))
}

/// Lists what to download for a flight as `[{"product", "attempts": [{"url", "source",
/// "needsSession"}]}]`.
///
/// # Safety
///
/// `query_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_planning_downloads_json(
    query_json: *const c_char,
) -> FlightDeckByteBuffer {
    match unsafe { read_json::<FlightWeatherQuery>(query_json) } {
        Ok(query) => json_ok(&flight_weather(&query)),
        Err(error) => error,
    }
}

/// Hands a downloaded product to the session. Returns `{"records"}` or `{"error"}`; on an error
/// what was held before stays.
///
/// # Safety
///
/// `session` must be null or a valid [`FlightDeckSession`] pointer without other references,
/// `product` null or a valid NUL-terminated UTF-8 C string, and `bytes` null or a reference to
/// `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_planning_ingest_json(
    session: *mut FlightDeckSession,
    product: *const c_char,
    bytes: *const u8,
    len: usize,
) -> FlightDeckByteBuffer {
    let (Some(session), Some(name)) = (unsafe { session.as_mut() }, unsafe { read_str(product) })
    else {
        return json_err("InvalidArgument", "session or product is null");
    };
    let name: value::StrDeserializer<'_, value::Error> = name.into_deserializer();
    let product = match PlanningProduct::deserialize(name) {
        Ok(product) => product,
        Err(error) => return json_err("InvalidArgument", error),
    };
    let data = if bytes.is_null() {
        &[]
    } else {
        // SAFETY: Caller guarantees `bytes` references `len` readable bytes.
        unsafe { slice::from_raw_parts(bytes, len) }
    };
    match session.ingest_planning(product, data) {
        Ok(records) => json_ok(&json!({ "records": records })),
        Err(error) => json_err("UnreadableProduct", error),
    }
}

/// Everything the session holds that a plan is evaluated against. It is quick to take, and stays as
/// it is whatever happens to the session. Free it with [`flightdeck_planning_snapshot_free`].
///
/// An evaluation takes a snapshot and not the session, because it is slow, and nothing that needs
/// the session may wait for it.
///
/// # Safety
///
/// `session` must be null or a valid [`FlightDeckSession`] pointer that nobody writes to during
/// this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_planning_snapshot(
    session: *const FlightDeckSession,
) -> *mut PlanningSnapshot {
    // SAFETY: Caller guarantees `session` is null or valid and not written to.
    unsafe { session.as_ref() }.map_or(core::ptr::null_mut(), |session| {
        Box::into_raw(Box::new(session.planning_snapshot()))
    })
}

/// Frees a snapshot. Null is allowed.
///
/// # Safety
///
/// `snapshot` must be null or come from [`flightdeck_planning_snapshot`] and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_planning_snapshot_free(snapshot: *mut PlanningSnapshot) {
    if !snapshot.is_null() {
        // SAFETY: Caller hands back what `flightdeck_planning_snapshot` made.
        drop(unsafe { Box::from_raw(snapshot) });
    }
}

/// Evaluates a plan against the weather, airspace and restrictions of a snapshot.
///
/// # Safety
///
/// `snapshot` must be null or a valid [`PlanningSnapshot`] pointer, and `input_json` null or a
/// valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_planning_evaluate_json(
    snapshot: *const PlanningSnapshot,
    input_json: *const c_char,
) -> FlightDeckByteBuffer {
    let Some(snapshot) = (unsafe { snapshot.as_ref() }) else {
        return json_err("InvalidArgument", "snapshot is null");
    };
    match unsafe { read_json::<PlanInput>(input_json) } {
        Ok(input) => match snapshot.evaluate(&input) {
            Ok(evaluation) => json_ok(&evaluation),
            Err(error) => json_err("CannotFly", error),
        },
        Err(error) => error,
    }
}

/// GeoJSON wind barbs for the visible map, from the forecast of a snapshot.
///
/// # Safety
///
/// `snapshot` must be null or a valid [`PlanningSnapshot`] pointer, and `query_json` null or a
/// valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_planning_wind_barbs_geojson(
    snapshot: *const PlanningSnapshot,
    query_json: *const c_char,
) -> FlightDeckByteBuffer {
    let Some(snapshot) = (unsafe { snapshot.as_ref() }) else {
        return json_err("InvalidArgument", "snapshot is null");
    };
    match unsafe { read_json::<BarbQuery>(query_json) } {
        Ok(query) => {
            FlightDeckByteBuffer::from_vec(snapshot.wind_barbs_geojson(&query).into_bytes())
        }
        Err(error) => error,
    }
}

/// The most serious airspace or flight restriction over a place as `{"name", "altitudeSummary",
/// "severity"}`, graded as the assessment of a plan grades it, or `null` where there is nothing to
/// act on.
///
/// # Safety
///
/// `session` must be null or a valid [`FlightDeckSession`] pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_spot_airspace_json(
    session: *const FlightDeckSession,
    now_utc_s: i64,
    lat_deg: f64,
    lon_deg: f64,
    is_ifr: bool,
) -> FlightDeckByteBuffer {
    let Some(session) = (unsafe { session.as_ref() }) else {
        return FlightDeckByteBuffer::empty();
    };
    let rules = if is_ifr {
        FlightRules::Ifr
    } else {
        FlightRules::Vfr
    };
    json_ok(&session.spot_airspace(now_utc_s, (lat_deg, lon_deg), rules))
}

/// Request for the list of radar frames of an origin.
///
/// # Safety
///
/// `origin_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_radar_frames_request_json(
    origin_json: *const c_char,
) -> FlightDeckByteBuffer {
    match unsafe { read_json::<WxOrigin>(origin_json) } {
        Ok(origin) => json_ok(&radar_frames_request(&origin)),
        Err(error) => error,
    }
}

/// Frame times of a frame list in Unix milliseconds, oldest first.
///
/// # Safety
///
/// `bytes` must be null or reference `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_radar_frames_json(
    bytes: *const u8,
    len: usize,
) -> FlightDeckByteBuffer {
    if bytes.is_null() {
        return json_err("InvalidArgument", "bytes is null");
    }
    // SAFETY: Caller guarantees `bytes` references `len` readable bytes.
    let data = unsafe { slice::from_raw_parts(bytes, len) };
    parse_radar_frames(data).map_or_else(
        || json_err("UnreadableProduct", "not a radar frame list"),
        |frames| json_ok(&frames),
    )
}

/// Request for one 256-pixel radar tile.
///
/// # Safety
///
/// `origin_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_radar_tile_request_json(
    origin_json: *const c_char,
    valid_unix_ms: i64,
    z: u8,
    x: u32,
    y: u32,
) -> FlightDeckByteBuffer {
    match unsafe { read_json::<WxOrigin>(origin_json) } {
        Ok(origin) => json_ok(&radar_tile_request(&origin, valid_unix_ms, z, x, y)),
        Err(error) => error,
    }
}
