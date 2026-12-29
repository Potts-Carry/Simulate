//! Integration tests for the choice of offline files across the C ABI.

use core::{ptr, slice};
use std::ffi::CString;

use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_byte_buffer_free, flightdeck_offline_areas_json,
    flightdeck_offline_plan_json,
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
fn a_choice_becomes_the_files_to_have() {
    let kewr = [40.6925, -74.1687];
    let kbos = [42.3629, -71.0064];
    let plan = reply(
        flightdeck_offline_plan_json,
        Some(json!({
            "choice": {
                "products": ["vfrCharts", "plates"],
                "areas": [
                    { "id": "home", "place": { "kind": "named", "area": "us-nj" } },
                    { "id": "near", "place": { "kind": "around", "centre": kewr, "radiusNm": 100.0 } },
                    {
                        "id": "flight",
                        "place": { "kind": "route", "places": [kewr, kbos], "airports": [kewr, kbos] },
                        "untilS": 1_798_000_000.0
                    }
                ],
                "kept": ["los-angeles"]
            },
            "published": [
                { "key": "new-york", "product": "vfrCharts", "bytes": 60, "boxes": [[-77.3, 39.8, -68.8, 44.3]] },
                {
                    "key": "los-angeles", "product": "vfrCharts", "bytes": 50,
                    "boxes": [[-121.7, 31.9, -114.9, 36.3]], "installed": true
                },
                {
                    "key": "dtpp/ne-1", "product": "plates", "bytes": 90,
                    "boxes": [[-73.8, 40.9, -66.9, 47.5]], "states": ["MA", "CT"]
                },
                { "key": "terrain/east", "product": "terrain", "bytes": 9, "boxes": [[-90.0, 40.0, -67.0, 55.0]] },
                {
                    "key": "seattle", "product": "vfrCharts", "bytes": 40,
                    "boxes": [[-125.0, 44.5, -117.0, 49.0]], "installed": true, "cameWithArea": true
                }
            ],
            "nowS": 1_797_900_000.0
        })),
    );
    assert_eq!(
        plan["files"],
        json!([
            { "key": "new-york", "product": "vfrCharts", "areas": ["home", "near", "flight"], "installed": false },
            { "key": "los-angeles", "product": "vfrCharts", "areas": [], "installed": true },
            { "key": "dtpp/ne-1", "product": "plates", "areas": ["near", "flight"], "installed": false }
        ])
    );
    assert_eq!(plan["areas"][0]["missingBytes"], json!(60));
    assert_eq!(
        plan["areas"][2]["products"][1]["keys"],
        json!(["dtpp/ne-1"])
    );
    assert_eq!(
        (&plan["bytes"], &plan["missingBytes"]),
        (&json!(200), &json!(150))
    );
    assert_eq!(plan["unneeded"], json!(["seattle"]));

    let refused = reply(flightdeck_offline_plan_json, None);
    assert!(refused.to_string().contains("InvalidArgument"), "{refused}");
}

#[test]
fn an_area_is_found_by_its_name() {
    let found = reply(
        flightdeck_offline_areas_json,
        Some(json!({ "text": "new j" })),
    );
    assert_eq!(
        found,
        json!([{
            "id": "us-nj", "title": "New Jersey", "group": "United States",
            "states": ["NJ"], "boxes": [[-75.6, 38.9, -73.8, 41.4]]
        }])
    );
    let all = reply(flightdeck_offline_areas_json, Some(json!({ "text": "" })));
    assert!(
        all.as_array().is_some_and(|areas| areas.len() > 90),
        "{all}"
    );
}
