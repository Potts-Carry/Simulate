//! The points of the map, drawn beside the session, across the C boundary.

use flightdeck_ffi::{
    flightdeck_aero_points, flightdeck_aero_points_free, flightdeck_aero_points_geojson,
    flightdeck_byte_buffer_free, flightdeck_session_free, flightdeck_session_new_on,
};

#[test]
fn points_are_drawn_without_the_session() {
    let moon = flightdeck_session_new_on(2);
    let points = unsafe { flightdeck_aero_points(moon) };
    // The session may change, and even end, while its points are drawn.
    unsafe { flightdeck_session_free(moon) };
    let drawn = unsafe {
        flightdeck_aero_points_geojson(points, -90.0, -180.0, 90.0, 180.0, 3.0, 63, 0, false, 0.0)
    };
    let text =
        String::from_utf8(unsafe { std::slice::from_raw_parts(drawn.ptr, drawn.len) }.to_vec());
    assert!(text.unwrap().contains("\"ident\""));
    unsafe { flightdeck_byte_buffer_free(drawn) };
    unsafe { flightdeck_aero_points_free(points) };
}

#[test]
fn without_a_session_nothing_is_drawn() {
    let nothing = unsafe { flightdeck_aero_points(std::ptr::null()) };
    assert!(nothing.is_null());
    let drawn = unsafe {
        flightdeck_aero_points_geojson(nothing, -1.0, -1.0, 1.0, 1.0, 9.0, 63, 0, false, 0.0)
    };
    assert_eq!(drawn.len, 0);
    unsafe { flightdeck_byte_buffer_free(drawn) };
    unsafe { flightdeck_aero_points_free(nothing) };
}
