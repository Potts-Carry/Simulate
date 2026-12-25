//! The preview and the real request, both taken across the C boundary.

use serde_json::{Value, json};

use super::super::flightdeck_fpl_prepare_wire_request_json;
use super::super::test_records::{T0, draft, json_arg, take_json};
use super::flightdeck_fpl_transmission_preview_json;

#[test]
fn a_signed_out_preview_carries_the_real_request_body() {
    let command = json_arg(&json!({ "command": "file", "record": draft() }));
    let signed_out = json_arg(&json!({ "state": "signed_out" }));
    let signed_in = json_arg(&json!({
        "state": "authenticated", "user_id": "u-918", "expires_at_unix": T0 + 3600
    }));
    let geometry = json_arg(&json!({
        "departure": "KDOV", "routeRaw": "ENO V29 DQO", "destination": "KPNE",
        "points": [], "alternates": [], "unresolved": []
    }));
    // SAFETY: Valid C strings.
    let preview = take_json(unsafe {
        flightdeck_fpl_transmission_preview_json(
            command.as_ptr(),
            signed_out.as_ptr(),
            geometry.as_ptr(),
            T0,
        )
    });
    // SAFETY: Valid C strings.
    let real = take_json(unsafe {
        flightdeck_fpl_prepare_wire_request_json(
            command.as_ptr(),
            signed_in.as_ptr(),
            geometry.as_ptr(),
            T0,
        )
    });
    let shown: Value =
        serde_json::from_str(preview["request"]["bodyJson"].as_str().unwrap()).unwrap();
    assert_eq!(shown, real["body"]);
    assert_eq!(preview["request"]["path"], real["path"]);
    assert_eq!(preview["wouldTransmit"], false);
    assert_eq!(preview["blocks"][0]["kind"], "authentication");
    assert!(
        preview["atsMessage"]["text"]
            .as_str()
            .unwrap()
            .starts_with("(FPL-N918SK-I")
    );
}
