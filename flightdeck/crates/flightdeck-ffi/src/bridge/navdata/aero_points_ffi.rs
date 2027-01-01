//! The airports, navaids and fixes that the map shows, drawn beside the session.

use super::super::FlightDeckByteBuffer;
use flightdeck_core::{AeroPoints, FlightDeckSession};

/// What the points of the map are drawn from. It is quick to take, and stays as it is whatever happens
/// to the session. Free it with [`flightdeck_aero_points_free`].
///
/// The points are drawn from this and not from the session, because that is slow, and no frame of the
/// screen may wait for it.
///
/// # Safety
///
/// `session` must be null or a valid [`FlightDeckSession`] pointer that nobody writes to during
/// this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_aero_points(
    session: *const FlightDeckSession,
) -> *mut AeroPoints {
    // SAFETY: Caller guarantees `session` is null or valid and not written to.
    unsafe { session.as_ref() }.map_or(core::ptr::null_mut(), |session| {
        Box::into_raw(Box::new(session.aero_points()))
    })
}

/// Frees what [`flightdeck_aero_points`] gave. Null is allowed.
///
/// # Safety
///
/// `points` must be null or come from [`flightdeck_aero_points`] and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_aero_points_free(points: *mut AeroPoints) {
    if !points.is_null() {
        // SAFETY: Caller hands back what `flightdeck_aero_points` made.
        drop(unsafe { Box::from_raw(points) });
    }
}

/// Returns zoom-decluttered GeoJSON (`FeatureCollection`) of airports, navaids, fixes, or
/// planetary sites (fails closed to empty when Earth navdata is unloaded or expired).
///
/// # Safety
///
/// `points` must be null or a valid [`AeroPoints`] pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_aero_points_geojson(
    points: *const AeroPoints,
    min_lat_deg: f64,
    min_lon_deg: f64,
    max_lat_deg: f64,
    max_lon_deg: f64,
    zoom: f64,
    category_mask: u32,
    chart_style_code: u8,
    opaque_paper_chart: bool,
    now_utc_s: f64,
) -> FlightDeckByteBuffer {
    // SAFETY: Caller guarantees `points` is null or valid.
    let Some(points) = (unsafe { points.as_ref() }) else {
        return FlightDeckByteBuffer::empty();
    };
    let json = points.geojson(
        (min_lat_deg, min_lon_deg, max_lat_deg, max_lon_deg),
        zoom,
        category_mask,
        chart_style_code,
        opaque_paper_chart,
        now_utc_s,
    );
    FlightDeckByteBuffer::from_vec(json.into_bytes())
}
