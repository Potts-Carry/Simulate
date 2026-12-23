//! A clearance taken from the open desk to the standby slot across the C boundary.

use serde_json::{Value, json};

use super::super::test_records::{DEPARTURE, T0, filed, json_arg, take_json};
use super::{
    flightdeck_fpl_clearance_desk_open_json, flightdeck_fpl_clearance_desk_reduce_json,
    flightdeck_fpl_clearance_load_standby_json,
};

const NOW: i64 = DEPARTURE - 20 * 60;

fn open() -> Value {
    let record = json_arg(&filed());
    // SAFETY: Valid C string.
    take_json(unsafe { flightdeck_fpl_clearance_desk_open_json(record.as_ptr(), T0) })
}

fn reduce(state: &Value, event: &Value) -> Value {
    let (state, event) = (json_arg(state), json_arg(event));
    // SAFETY: Valid C strings.
    take_json(unsafe {
        flightdeck_fpl_clearance_desk_reduce_json(state.as_ptr(), event.as_ptr(), NOW)
    })
}

fn load(state: &Value, record: &Value) -> Value {
    let (state, record) = (json_arg(state), json_arg(record));
    // SAFETY: Valid C strings.
    take_json(unsafe {
        flightdeck_fpl_clearance_load_standby_json(state.as_ptr(), record.as_ptr(), NOW)
    })
}

fn clearance() -> Value {
    json!({
        "callsign": "N918SK",
        "departure": "KDOV",
        "clearanceLimit": { "kind": "airport", "ident": "KPNE" },
        "route": { "kind": "fullRoute", "routeText": "ENO V29 DQO V157 ARD" },
        "initialClimb": { "kind": "maintain", "altitudeFt": 3000 },
        "expectAltitude": { "altitudeFt": 6000, "minutesAfterDeparture": 10 },
        "departureFrequencyKhz": 132_425,
        "squawk": "4271",
        "release": { "voidTimeUnix": DEPARTURE },
        "issuingFacility": "Dover Approach",
        "issuedAtUnix": NOW,
        "revision": 1,
        "rawText": "CLEARED TO KPNE VIA ENO V29 DQO V157 ARD",
        "isSimulated": true
    })
}

#[test]
fn a_clearance_goes_from_request_to_standby() {
    let events = [
        json!({ "event": "availabilityChanged", "departure": "KDOV",
                "availability": { "kind": "offered" } }),
        json!({ "event": "requested" }),
        json!({ "event": "clearanceReceived", "clearance": clearance() }),
    ];
    let received = events
        .iter()
        .fold(open(), |state, event| reduce(&state, event));
    assert_eq!(received["phase"], json!({ "kind": "received" }));
    assert_eq!(received["isSimulated"], true);
    assert_eq!(received["rejection"], Value::Null);

    let record = serde_json::to_value(filed()).unwrap();
    let too_soon = load(&received, &record);
    assert_eq!(too_soon["error"]["code"], "ClearanceError");

    let accepted = reduce(
        &received,
        &json!({ "event": "acknowledged", "revision": 1 }),
    );
    let loaded = load(&accepted, &record);
    assert_eq!(loaded["plan"], record["plan"]);
    assert_eq!(
        loaded["standby"]["plan"]["route_raw"],
        "ENO V29 DQO V157 ARD"
    );
    assert_eq!(loaded["standby"]["label"], "SIMULATED Clearance");
}

#[test]
fn a_refused_event_returns_the_state_with_a_rejection() {
    let state = open();
    let refused = reduce(&state, &json!({ "event": "requested" }));
    assert_eq!(refused["rejection"]["code"], "notRequestable");
    assert_eq!(refused["desk"], state["desk"]);
}

#[test]
fn malformed_input_is_an_error_envelope_naming_the_argument() {
    let bad_event = reduce(&open(), &json!({ "event": "launch" }));
    assert_eq!(bad_event["error"]["code"], "InvalidJson");
    let message = bad_event["error"]["message"].as_str().unwrap();
    assert!(message.starts_with("event_json: "), "{message}");
    // SAFETY: Null is an allowed argument.
    let null = take_json(unsafe { flightdeck_fpl_clearance_desk_open_json(core::ptr::null(), T0) });
    assert_eq!(null["error"]["code"], "InvalidArgument");
}
