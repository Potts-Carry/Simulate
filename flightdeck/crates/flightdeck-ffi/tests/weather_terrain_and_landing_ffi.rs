//! Integration tests for terrain colours.

use core::slice;

use flightdeck_ffi::*;
use serde_json::Value;

fn text(buf: FlightDeckByteBuffer) -> String {
    if buf.ptr.is_null() {
        return String::new();
    }
    let bytes = unsafe { slice::from_raw_parts(buf.ptr, buf.len) }.to_vec();
    unsafe { flightdeck_byte_buffer_free(buf) };
    String::from_utf8(bytes).unwrap_or_default()
}

#[test]
fn an_unknown_ground_does_not_hide_terrain() {
    assert!(flightdeck_svs_ground_inhibited(10.0, 0.0));
    assert!(!flightdeck_svs_ground_inhibited(10.0, f64::NAN));
    assert_eq!(flightdeck_svs_quantized_altitude_m(914.4), 915.0);
    let on_runway = text(flightdeck_svs_terrain_color_json(false, 10.0, 0.0));
    let unknown = text(flightdeck_svs_terrain_color_json(false, 10.0, f64::NAN));
    assert_ne!(on_runway, unknown);
    let buildings: Value =
        serde_json::from_str(&text(flightdeck_svs_building_color_json(914.4, 0.0))).unwrap();
    assert_eq!(buildings[0], "interpolate");
}
