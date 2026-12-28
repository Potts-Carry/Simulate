//! Planning entry points through the C interface.

use std::ffi::CString;

use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_byte_buffer_free, flightdeck_planning_downloads_json,
    flightdeck_planning_evaluate_json, flightdeck_planning_ingest_json,
    flightdeck_planning_snapshot, flightdeck_planning_snapshot_free, flightdeck_radar_frames_json,
    flightdeck_radar_tile_request_json, flightdeck_session_free, flightdeck_session_new_on,
};
use serde_json::{Value, json};

#[cfg(test)]
fn take(buffer: FlightDeckByteBuffer) -> Value {
    let value = {
        let bytes = unsafe { std::slice::from_raw_parts(buffer.ptr, buffer.len) };
        serde_json::from_slice(bytes).unwrap()
    };
    unsafe { flightdeck_byte_buffer_free(buffer) };
    value
}

#[cfg(test)]
fn text(value: &Value) -> CString {
    CString::new(value.to_string()).unwrap()
}

#[test]
fn a_flight_is_downloaded_handed_over_and_evaluated() {
    let now = 1_798_034_400_i64;
    let query = text(&json!({
        "origin": { "kind": "relay", "baseUrl": "https://relay.test" },
        "points": [[40.6925, -74.1687], [40.5829, -74.7366]],
        "airports": [[40.6925, -74.1687], [40.5829, -74.7366]],
        "departureUnix": now, "arrivalUnix": now + 900, "nowUnix": now,
    }));
    let downloads = take(unsafe { flightdeck_planning_downloads_json(query.as_ptr()) });
    let first = &downloads[0];
    assert_eq!(first["product"], "observations");
    assert_eq!(first["attempts"][0]["needsSession"], true);

    let session = flightdeck_session_new_on(0);
    let product = CString::new("observations").unwrap();
    let metar = br#"[{"icaoId":"KEWR","obsTime":1798034000,"lat":40.683,"lon":-74.169,
        "rawOb":"METAR KEWR 231353Z 31014KT 10SM BKN040","visib":"10+",
        "clouds":[{"cover":"BKN","base":4000}]}]"#;
    let read = take(unsafe {
        flightdeck_planning_ingest_json(session, product.as_ptr(), metar.as_ptr(), metar.len())
    });
    assert_eq!(read["records"], 1);
    let refused = take(unsafe {
        flightdeck_planning_ingest_json(session, product.as_ptr(), b"<html>".as_ptr(), 6)
    });
    assert_eq!(refused["error"]["code"], "UnreadableProduct");

    let plan = text(&json!({
        "fixes": [
            { "ident": "KEWR", "latitudeDeg": 40.6925, "longitudeDeg": -74.1687 },
            { "ident": "N51", "latitudeDeg": 40.5829, "longitudeDeg": -74.7366 },
        ],
        "departureElevationFt": 17, "destinationElevationFt": 195, "cruiseAltitudeFt": 2500,
        "ceilingFt": 12000, "departureUnix": now, "nowUnix": now, "rules": "vfr",
        "cruiseTasKt": 120, "cruiseBurnGph": 9, "corridorWidthNm": 8,
    }));
    let snapshot = unsafe { flightdeck_planning_snapshot(session) };
    // A snapshot stands on its own: the session may change, and even end, while it is in use.
    unsafe { flightdeck_session_free(session) };
    let evaluation = take(unsafe { flightdeck_planning_evaluate_json(snapshot, plan.as_ptr()) });
    unsafe { flightdeck_planning_snapshot_free(snapshot) };
    assert_eq!(evaluation["departure"]["observed"]["station"], "KEWR");
    assert_eq!(evaluation["log"]["legs"][0]["to"], "N51");
    let nothing = unsafe { flightdeck_planning_snapshot(std::ptr::null()) };
    let refused = take(unsafe { flightdeck_planning_evaluate_json(nothing, plan.as_ptr()) });
    assert_eq!(refused["error"]["code"], "InvalidArgument");
}

#[test]
fn radar_requests_name_the_frame_and_tile() {
    let frames = br#"{"frames":[{"validUnixMs":2000},{"validUnixMs":1000}]}"#;
    let times = take(unsafe { flightdeck_radar_frames_json(frames.as_ptr(), frames.len()) });
    assert_eq!(times, json!([1000, 2000]));
    let origin = text(&json!({ "kind": "relay", "baseUrl": "https://relay.test" }));
    let tile =
        take(unsafe { flightdeck_radar_tile_request_json(origin.as_ptr(), 2000, 7, 37, 48) });
    assert_eq!(
        tile["url"],
        "https://relay.test/v1/wx/radar/2000/7/37/48.png"
    );
}
