//! Integration tests for the planned cruise across the C ABI.

use core::{ptr, slice};
use std::ffi::CString;

use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_byte_buffer_free, flightdeck_fpl_planned_cruise_json,
    flightdeck_fpl_write_cruise_json,
};
use serde_json::{Value, json};

type Entry = unsafe extern "C" fn(*const core::ffi::c_char) -> FlightDeckByteBuffer;

fn reply(entry: Entry, request: Option<Value>) -> Value {
    let request = request.map(|r| CString::new(r.to_string()).unwrap());
    // SAFETY: The request is null or a valid C string, and the buffer is freed once.
    unsafe {
        let buf = entry(request.as_ref().map_or(ptr::null(), |r| r.as_ptr()));
        let value = serde_json::from_slice(slice::from_raw_parts(buf.ptr, buf.len)).unwrap();
        flightdeck_byte_buffer_free(buf);
        value
    }
}

#[test]
fn a_written_cruise_is_planned_and_written_back() {
    let written = json!({
        "cruisingSpeed": { "kind": "mach", "value": 82 },
        "cruisingLevel": { "kind": "vfr" }
    });
    let planned = reply(flightdeck_fpl_planned_cruise_json, Some(written.clone()));
    assert_eq!(planned["altitudeFt"], Value::Null);
    assert!((planned["knots"].as_f64().unwrap() - 472.32).abs() < 0.01);

    let write = |altitude: Value, is_altitude_chosen: bool| {
        reply(
            flightdeck_fpl_write_cruise_json,
            Some(json!({
                "written": written,
                "planned": { "knots": planned["knots"], "altitudeFt": altitude },
                "isAltitudeChosen": is_altitude_chosen
            })),
        )
    };
    assert_eq!(write(json!(5500), false), written);
    assert_eq!(
        write(json!(5500), true)["cruisingLevel"],
        json!({ "kind": "altitude_hundreds_ft", "value": 55 })
    );
}

#[test]
fn a_bad_request_is_refused() {
    for entry in [
        flightdeck_fpl_planned_cruise_json as Entry,
        flightdeck_fpl_write_cruise_json,
    ] {
        for request in [None, Some(json!({}))] {
            assert!(reply(entry, request)["error"].is_object());
        }
    }
}
