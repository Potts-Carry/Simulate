//! Integration tests for the texts of the filing form across the C ABI.

use core::{ptr, slice};
use std::ffi::CString;

use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_byte_buffer_free, flightdeck_fpl_form_text_unit_json,
    flightdeck_fpl_read_form_text_json, flightdeck_fpl_show_form_text_json,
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
fn a_text_is_read_and_shown() {
    let form = |text: &str, kind: &str| Some(json!({ "text": text, "kind": kind }));
    let read = |text, kind| reply(flightdeck_fpl_read_form_text_json, form(text, kind));
    assert_eq!(read("90", "level"), json!({ "value": "A090" }));
    assert_eq!(
        read("VFR/055", "levelOrVfrAltitude"),
        json!({ "value": "VFR/055" })
    );
    assert!(read("VFR/055", "level")["problem"].is_string());
    assert!(read("AFIL", "aerodrome")["problem"].is_string());
    assert_eq!(read("afil", "departure"), json!({ "value": "AFIL" }));

    assert_eq!(
        reply(flightdeck_fpl_show_form_text_json, form("A055", "level")),
        json!({ "text": "5,500", "editable": "5500", "unit": "ft" })
    );
    let unit = |text| reply(flightdeck_fpl_form_text_unit_json, form(text, "speed"));
    assert_eq!(unit("115"), json!("kt"));
    assert_eq!(unit("M084"), Value::Null);
}

#[test]
fn a_bad_request_is_refused() {
    for entry in [
        flightdeck_fpl_read_form_text_json as Entry,
        flightdeck_fpl_show_form_text_json,
        flightdeck_fpl_form_text_unit_json,
    ] {
        assert_eq!(reply(entry, None)["error"]["code"], "InvalidArgument");
        let unknown = json!({ "text": "", "kind": "color" });
        assert_eq!(reply(entry, Some(unknown))["error"]["code"], "InvalidJson");
    }
}
