//! A clearance taken from the open desk to the standby slot across the C boundary.

use flightdeck_core::FlightDeckSession;
use serde_json::{Value, json};

use super::super::test_records::{NOW, T0, delaware, filed, json_arg, take_json, v29_database};
use super::{
    flightdeck_fpl_clearance_desk_open_json, flightdeck_fpl_clearance_desk_reduce_json,
    flightdeck_fpl_clearance_load_standby_json,
};

use crate::bridge::cifp::{FlightDeckCifpDb, flightdeck_cifp_free, flightdeck_cifp_open_bytes};

fn open() -> Value {
    let record = json_arg(&filed());
    // SAFETY: Valid C string.
    take_json(unsafe { flightdeck_fpl_clearance_desk_open_json(record.as_ptr(), T0) })
}

fn reduce(state: &Value, event: &Value) -> Value {
    reduce_with(core::ptr::null(), state, event)
}

fn reduce_with(airways: *const FlightDeckCifpDb, state: &Value, event: &Value) -> Value {
    reduce_in(core::ptr::null(), airways, state, event)
}

fn reduce_in(
    session: *const FlightDeckSession,
    airways: *const FlightDeckCifpDb,
    state: &Value,
    event: &Value,
) -> Value {
    let (state, event) = (json_arg(state), json_arg(event));
    // SAFETY: Null or live session and database, and valid C strings.
    take_json(unsafe {
        flightdeck_fpl_clearance_desk_reduce_json(
            session,
            airways,
            state.as_ptr(),
            event.as_ptr(),
            NOW,
        )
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
        "release": { "voidTimeUnix": NOW + 20 * 60 },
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

#[test]
fn a_transition_joins_the_filed_airway_with_the_open_database() {
    let bytes = v29_database();
    // SAFETY: The bytes are valid for their length.
    let airways = unsafe { flightdeck_cifp_open_bytes(bytes.as_ptr(), bytes.len()) };
    assert!(!airways.is_null());
    let mut clearance = clearance();
    clearance["route"] = json!({ "kind": "asFiled" });
    clearance["sid"] = json!({ "name": "PORTT4", "transition": "BLARE" });
    let received = json!({ "event": "clearanceReceived", "clearance": clearance });
    let acknowledged = json!({ "event": "acknowledged", "revision": 1 });
    let record = serde_json::to_value(filed()).unwrap();
    for (database, route) in [
        (airways.cast_const(), "PORTT4 BLARE V29 DQO"),
        (core::ptr::null(), "PORTT4 BLARE ENO V29 DQO"),
    ] {
        let desk = reduce(&reduce_with(database, &open(), &received), &acknowledged);
        assert_eq!(load(&desk, &record)["standby"]["plan"]["route_raw"], route);
    }
    // SAFETY: Opened above and freed once.
    unsafe { flightdeck_cifp_free(airways) };
}

#[test]
fn plain_language_in_a_clearance_does_not_enter_its_route() {
    let mut clearance = clearance();
    clearance["route"] =
        json!({ "kind": "fullRoute", "routeText": "ENO V29 DQO. HAVE A GOOD DAY" });
    let received = json!({ "event": "clearanceReceived", "clearance": clearance });
    let acknowledged = json!({ "event": "acknowledged", "revision": 1 });
    let record = serde_json::to_value(filed()).unwrap();
    let session = delaware();
    let desk = reduce_in(&raw const session, core::ptr::null(), &open(), &received);
    let standby = &load(&reduce(&desk, &acknowledged), &record)["standby"];
    assert_eq!(standby["plan"]["route_raw"], "ENO V29 DQO");
    let note = standby["note"].as_str().unwrap();
    assert!(note.contains("Not read: HAVE A GOOD DAY"), "{note}");
}
