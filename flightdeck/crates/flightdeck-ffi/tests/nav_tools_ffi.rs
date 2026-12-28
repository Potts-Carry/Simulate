//! Integration tests for the coordinate, crossing, time-on-target and sequencing entry points.

use core::{ptr, slice};
use std::ffi::CString;

use flightdeck_ffi::*;
use serde_json::{Value, json};

fn text(buf: FlightDeckByteBuffer) -> String {
    let bytes = unsafe { slice::from_raw_parts(buf.ptr, buf.len) }.to_vec();
    unsafe { flightdeck_byte_buffer_free(buf) };
    String::from_utf8(bytes).unwrap_or_default()
}

fn value(buf: FlightDeckByteBuffer) -> Value {
    serde_json::from_str(&text(buf)).unwrap_or_default()
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}

fn point(latitude_deg: f64, longitude_deg: f64) -> FlightDeckOptionalPoint {
    FlightDeckOptionalPoint {
        is_set: true,
        latitude_deg,
        longitude_deg,
    }
}

#[test]
fn coordinate_options_reach_the_host() {
    let options = value(flightdeck_format_coordinate_options_json(
        40.422_957,
        -105.519_251,
        true,
    ));
    assert_eq!(options.as_array().map(Vec::len), Some(6));
    assert_eq!(options[5]["value"], "13TDE5595174832");
    assert_eq!(options[1]["isDefault"], true);
    let moon = value(flightdeck_format_coordinate_options_json(1.0, 2.0, false));
    assert_eq!(moon.as_array().map(Vec::len), Some(3));
    let nowhere = value(flightdeck_format_coordinate_options_json(
        f64::NAN,
        0.0,
        true,
    ));
    assert_eq!(nowhere, json!([]));
    assert_eq!(
        text(flightdeck_format_icao_coordinate(40.6925, -74.1687)),
        "4042N07410W"
    );
    let raw = cstr("4030N07415W");
    let typed = value(unsafe { flightdeck_parse_coordinate_json(raw.as_ptr(), true) });
    assert_eq!(typed["latitudeDeg"], 40.5);
    assert_eq!(typed["isRouteText"], true);
    let null = value(unsafe { flightdeck_parse_coordinate_json(ptr::null(), true) });
    assert_eq!(null, Value::Null);
    let raw = cstr("13TDE559748");
    let grid = value(unsafe { flightdeck_parse_coordinate_json(raw.as_ptr(), true) });
    assert_eq!(grid["isRouteText"], false);
    let moon = value(unsafe { flightdeck_parse_coordinate_json(raw.as_ptr(), false) });
    assert_eq!(moon, Value::Null);
}

#[test]
fn bearings_convert_there_and_back() {
    let true_deg = flightdeck_magnetic_to_true_deg(5.0, 40.0, -74.0);
    assert!(true_deg > 340.0 && true_deg < 360.0, "{true_deg}");
    let back = flightdeck_true_to_magnetic_deg(true_deg, 40.0, -74.0);
    assert!((back - 5.0).abs() < 1e-9, "{back}");
}

#[test]
fn a_crossing_is_previewed_or_explained() {
    let lengths = value(flightdeck_cross_bearing_leg_lengths_json());
    assert_eq!(lengths["presetsNm"], json!([1.0, 2.0, 5.0, 10.0]));
    let mut request = json!({
        "ident": "SBJ", "latitudeDeg": 40.583, "longitudeDeg": -74.742, "bearingDeg": 270.0,
        "reference": "true", "legLengthNm": 5.0, "isEarth": true, "bodyRadiusMeters": 6_371_000.0,
    });
    let raw = cstr(&request.to_string());
    let leg = value(unsafe { flightdeck_cross_bearing_leg_json(raw.as_ptr()) });
    assert_eq!(leg["ident"], "SBJ-IN270T-5");
    assert!(leg["longitudeDeg"].as_f64() > Some(-74.742));

    request["bearingDeg"] = json!(400.0);
    let raw = cstr(&request.to_string());
    let refused = value(unsafe { flightdeck_cross_bearing_leg_json(raw.as_ptr()) });
    assert_eq!(refused["error"]["code"], "InvalidCrossing");
    let null = value(unsafe { flightdeck_cross_bearing_leg_json(ptr::null()) });
    assert_eq!(null["error"]["code"], "InvalidArgument");
}

#[test]
fn a_time_is_read_written_and_solved() {
    let raw = cstr("00:10:00");
    let not_before = 86_400 * 20_000 + 23 * 3_600;
    let read = value(unsafe { flightdeck_parse_tot_entry_json(raw.as_ptr(), 0, not_before) });
    assert_eq!(read["totUtcS"], 86_400 * 20_001 + 600);
    assert_eq!(
        text(flightdeck_format_clock(86_400 * 20_001 + 600, 0)),
        "00:10:00Z"
    );
    let raw = cstr("half past nine");
    let refused = value(unsafe { flightdeck_parse_tot_entry_json(raw.as_ptr(), 0, not_before) });
    assert_eq!(refused["error"]["code"], "InvalidTime");

    let input = json!({
        "route": [
            { "id": "a", "ident": "A", "latitudeDeg": 40.0, "longitudeDeg": -74.0 },
            { "id": "b", "ident": "B", "latitudeDeg": 41.0, "longitudeDeg": -74.0, "totUtcS": 1_800 },
        ],
        "activeIndex": 1,
        "ownship": { "latitudeDeg": 40.0, "longitudeDeg": -74.0, "groundSpeedKt": 90.0 },
        "nowUtcS": 0.0, "crossing": null, "bodyRadiusMeters": 6_371_000.0, "displayUtcOffsetS": 0,
    });
    let raw = cstr(&input.to_string());
    let solved = value(unsafe { flightdeck_solve_tot_json(raw.as_ptr()) });
    assert_eq!(solved["guidance"]["phase"], "speedUp");
    assert_eq!(solved["points"][0]["clock"], "00:30:00Z");
}

#[test]
fn sequencing_reports_a_timed_crossing() {
    let input = FlightDeckSequencingInput {
        ownship: point(40.001, -74.0),
        leg_start: point(39.0, -74.0),
        active: point(40.0, -74.0),
        next: point(41.0, -74.0),
        ground_speed_kt: 120.0,
        body_radius_meters: 6_371_000.0,
        role_tag_utf8: ptr::null(),
        is_fly_over: false,
        has_time_on_target: true,
        active_is_missed_approach: false,
        next_is_missed_approach: false,
        is_suspended: false,
    };
    let crossed = unsafe { flightdeck_decide_sequencing(input) };
    assert_eq!((crossed.action, crossed.is_crossed), (1, true));
    assert!((crossed.crossed_ago_s - 1.8).abs() < 0.1, "{crossed:?}");
    let without_fix = unsafe {
        flightdeck_decide_sequencing(FlightDeckSequencingInput {
            ownship: FlightDeckOptionalPoint::default(),
            ..input
        })
    };
    assert_eq!((without_fix.action, without_fix.is_crossed), (0, false));
}

#[test]
fn overrides_go_out_and_come_back() {
    let waypoint = json!({
        "id": "1", "pointKey": "nav:SBJ", "ident": "SBJ", "kind": "vor", "name": "Solberg",
        "region": "K6", "latitudeDeg": 40.583, "longitudeDeg": -74.742, "altitudeDatumM": 0.0,
        "runways": [], "airwayOrProcedureTag": "", "altitudeConstraintTag": "",
        "altitudeConstraint": { "kind": "none" }, "turnType": "Fly-By", "turnDirection": "Auto",
        "procedureRoleTag": "", "isMissedApproach": false,
    });
    let mut timed = waypoint.clone();
    timed["totUtcS"] = json!(1_798_000_000);
    let raw = cstr(&json!([timed]).to_string());
    let saved = text(unsafe { flightdeck_waypoint_overrides_extract_json(raw.as_ptr()) });
    assert!(saved.contains("\"tot_utc_s\":1798000000"), "{saved}");
    let saved = cstr(&saved);
    let plain = cstr(&json!([waypoint]).to_string());
    let restored =
        value(unsafe { flightdeck_waypoint_overrides_apply_json(saved.as_ptr(), plain.as_ptr()) });
    assert_eq!(restored[0]["totUtcS"], 1_798_000_000);
}

#[test]
fn daylight_reaches_the_host() {
    // 2026-12-23 17:00Z, noon in New Jersey.
    let noon = 1_798_045_200;
    let newark = value(flightdeck_daylight_json(40.6925, -74.1687, noon));
    let sunset = newark["sunsetUnix"].as_i64().unwrap_or_default();
    // 16:34 local time.
    assert!((sunset - (noon + 16_440)).abs() <= 60, "{newark}");
    assert_eq!(newark["isNight"], false);
    let polar_night = value(flightdeck_daylight_json(85.0, 0.0, noon));
    assert_eq!(polar_night["sunriseUnix"], Value::Null);
    assert_eq!(polar_night["isNight"], true);
    let nowhere = value(flightdeck_daylight_json(f64::NAN, 0.0, noon));
    assert_eq!(nowhere["sunriseUnix"], Value::Null);
}

#[test]
fn a_leg_is_framed_or_refused() {
    let mut framing = json!({
        "latitudeDeg": 40.799, "longitudeDeg": -74.415, "legLengthNm": 5.0,
        "legLengthPoints": 100.0, "rightPoints": 0.0, "downPoints": 150.0,
        "mapBearingDeg": 0.0, "bodyRadiusM": 6_371_008.8,
    });
    let raw = cstr(&framing.to_string());
    let view = value(unsafe { flightdeck_frame_leg_json(raw.as_ptr()) });
    assert!(
        view["latitudeDeg"].as_f64().unwrap_or_default() > 40.9,
        "{view}"
    );
    framing["latitudeDeg"] = json!(89.0);
    let raw = cstr(&framing.to_string());
    assert_eq!(
        value(unsafe { flightdeck_frame_leg_json(raw.as_ptr()) }),
        Value::Null
    );
}

#[test]
fn an_edit_and_its_places_reach_the_map() {
    let point = |lat: f64, lon: f64| json!({ "latitudeDeg": lat, "longitudeDeg": lon });
    let (newark, solberg, boston) = (
        point(40.69, -74.17),
        point(40.58, -74.74),
        point(42.36, -71.01),
    );
    let edit = json!({ "before": [newark, boston], "after": [newark, solberg, boston] });
    let raw = cstr(&edit.to_string());
    let focus = value(unsafe { flightdeck_route_edit_focus_json(raw.as_ptr()) });
    assert_eq!(focus.as_array().map(Vec::len), Some(3), "{focus}");

    let mut framing = json!({
        "places": [[40.69, -74.17], [42.36, -71.01]], "widthPoints": 834.0, "heightPoints": 1194.0,
    });
    let raw = cstr(&framing.to_string());
    let view = value(unsafe { flightdeck_frame_places_json(raw.as_ptr()) });
    assert!(view["zoom"].as_f64().is_some(), "{view}");
    framing["now"] = view;
    framing["now"]["bearingDeg"] = json!(0.0);
    framing["now"]["pitchDeg"] = json!(0.0);
    let raw = cstr(&framing.to_string());
    assert_eq!(
        value(unsafe { flightdeck_frame_places_json(raw.as_ptr()) }),
        Value::Null,
        "the map shows them already"
    );
}

#[test]
fn the_buttons_of_a_map_reach_the_host() {
    let (street, region) = (16.0, 8.0);
    assert_eq!(flightdeck_map_buttons(0.0, 0.0, region, false), 0);
    assert_eq!(
        flightdeck_map_buttons(0.0, 0.0, street, false),
        FLIGHTDECK_MAP_BUTTON_LEAN
    );
    assert_eq!(
        flightdeck_map_buttons(45.0, 30.0, region, false),
        FLIGHTDECK_MAP_BUTTON_LAY_FLAT | FLIGHTDECK_MAP_BUTTON_COMPASS
    );
    assert_eq!(
        flightdeck_map_buttons(0.0, 0.0, region, true),
        FLIGHTDECK_MAP_BUTTON_COMPASS
    );
    assert!(flightdeck_map_least_lean_deg() > 0.0);
}

#[test]
fn route_words_reach_the_host() {
    let read = |words: &Value, is_flight_plan| {
        let words = cstr(&words.to_string());
        value(unsafe { flightdeck_read_route_words_json(words.as_ptr(), is_flight_plan) })
    };
    let words = json!(["SBJ.V3.MXE", "13TDE180020"]);
    let word = |text: &str, is_refused: bool| json!({ "text": text, "isRefused": is_refused });
    let expected = |is_refused| {
        json!([
            word("SBJ", false),
            word("V3", false),
            word("MXE", false),
            word("13TDE180020", is_refused)
        ])
    };
    assert_eq!(read(&words, false), expected(false));
    assert_eq!(read(&words, true), expected(true));
    let broken = value(unsafe { flightdeck_read_route_words_json(ptr::null(), true) });
    assert_eq!(broken["error"]["code"], "InvalidArgument");

    let typed = cstr("kewr dct B AL 180 020");
    let split = value(unsafe { flightdeck_split_route_words_json(typed.as_ptr()) });
    assert_eq!(split, json!(["KEWR", "B AL 180 020"]));
    let nothing = value(unsafe { flightdeck_split_route_words_json(ptr::null()) });
    assert_eq!(nothing, json!([]));

    let (field, space) = (cstr("KSFO TRUKN2 "), cstr(" "));
    let edit = unsafe { flightdeck_edit_route_field_json(field.as_ptr(), space.as_ptr()) };
    let expected = json!({ "finished": ["KSFO", "TRUKN2"], "open": "" });
    assert_eq!(value(edit), expected);
    let unread = cstr(&json!(["TRUKN2"]).to_string());
    let left = text(unsafe { flightdeck_route_field_text(unread.as_ptr(), ptr::null()) });
    assert_eq!(left, "TRUKN2 ");
    let refused = value(unsafe { flightdeck_route_field_text(ptr::null(), ptr::null()) });
    assert_eq!(refused["error"]["code"], "InvalidArgument");

    let missing = cstr(&json!(["XYZZY"]).to_string());
    let note = text(unsafe { flightdeck_describe_unresolved_words(missing.as_ptr()) });
    assert_eq!(note, "Not found: XYZZY.");
    let radial = cstr("QQQ180020");
    let reason = text(unsafe { flightdeck_describe_missing_station(radial.as_ptr(), true) });
    assert!(
        reason.contains("QQQ, which is not in the navigation data"),
        "{reason}"
    );
}
