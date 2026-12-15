//! Integration tests for `flightdeck-ffi` briefing C-ABI entry points.

use core::{ptr, slice};
use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_briefing_airport_badges_json,
    flightdeck_briefing_build_geojson_json, flightdeck_briefing_execute_tool_json,
    flightdeck_briefing_fallback_qa_json, flightdeck_briefing_parse_ngb_json,
    flightdeck_briefing_plan_tour_bundle_json, flightdeck_briefing_validate_tour_json,
    flightdeck_byte_buffer_free, flightdeck_decode_aviation_text_json, flightdeck_session_free,
    flightdeck_session_new_on,
};
use serde_json::{Value, json};

unsafe fn take_utf8_and_free(buf: FlightDeckByteBuffer) -> String {
    if buf.ptr.is_null() || buf.len == 0 {
        return String::new();
    }
    let bytes = unsafe { slice::from_raw_parts(buf.ptr, buf.len) }.to_vec();
    unsafe { flightdeck_byte_buffer_free(buf) };
    String::from_utf8(bytes).unwrap_or_default()
}

fn sample_ewr_ddntm_json() -> String {
    json!({
        "ddntm": {
            "closedUnsafeNotam": [{
                "location": "EWR",
                "notamRecord": [{
                    "notamLocation": "EWR",
                    "notamNumber": "12/069",
                    "notamKeyword": "RWY_NOTAM_KEYWORD",
                    "encodedText": "!EWR 12/069 EWR RWY 11/29 CLSD",
                    "plainText": "Newark RWY 11/29 closed"
                }]
            }]
        }
    })
    .to_string()
}

#[test]
fn parse_geojson_and_badges_work_with_null_session() {
    let ngb = json!({
        "ddntm": {
            "closedUnsafeNotam": [{
                "location": "EWR",
                "notamRecord": [{
                    "notamLocation": "EWR",
                    "notamNumber": "12/069",
                    "notamKeyword": "RWY_NOTAM_KEYWORD",
                    "encodedText": "!EWR 12/069 EWR RWY 11/29 CLSD",
                    "plainText": "Newark RWY 11/29 closed"
                }]
            }]
        },
        "metar": {
            "isEmpty": false,
            "metarSection": [{
                "metars": [{
                    "airportId": "KAGC",
                    "geometry": { "location": { "latitude": 40.3544, "longitude": -79.9302 } },
                    "currentMetar": {
                        "condition": "LIFR",
                        "text": { "encodedText": "KAGC 141853Z 27010KT 1/2SM FG OVC002" }
                    }
                }]
            }]
        }
    })
    .to_string();
    let ctx = json!({ "keyAirports": ["KEWR", "KAGC"], "flightRules": "IFR" }).to_string();

    let items_json = unsafe {
        take_utf8_and_free(flightdeck_briefing_parse_ngb_json(
            ptr::null(),
            ngb.as_ptr(),
            ngb.len(),
            ctx.as_ptr(),
            ctx.len(),
        ))
    };
    let items: Value = serde_json::from_str(&items_json).unwrap_or_default();
    assert_eq!(items.as_array().map_or(0, Vec::len), 2);

    let geo_req = json!({
        "items": items,
        "visibleGroups": ["TFR", "NOTAM", "WX", "METAR"],
        "itemFilters": ["Closed", "TFR", "Areas", "Airport", "Obstacles", "Weather"],
        "selectedItemIds": ["metar-KAGC"],
        "runwayClosures": []
    })
    .to_string();
    let geo_json = unsafe {
        take_utf8_and_free(flightdeck_briefing_build_geojson_json(
            geo_req.as_ptr(),
            geo_req.len(),
        ))
    };
    let geo: Value = serde_json::from_str(&geo_json).unwrap_or_default();
    assert!(
        geo.get("features")
            .and_then(|v| v.as_array())
            .is_some_and(|f| !f.is_empty())
    );

    let badge_req = json!({
        "items": items,
        "visibleGroups": ["TFR", "NOTAM", "WX", "METAR"],
        "itemFilters": ["Closed", "TFR", "Areas", "Airport", "Obstacles", "Weather"]
    })
    .to_string();
    let badges_json = unsafe {
        take_utf8_and_free(flightdeck_briefing_airport_badges_json(
            badge_req.as_ptr(),
            badge_req.len(),
        ))
    };
    assert!(badges_json.starts_with('['));
}

#[test]
fn live_session_anchors_runway_notam_and_validates_tour_and_tools() {
    let sess = flightdeck_session_new_on(0);
    assert!(!sess.is_null());

    let ngb = sample_ewr_ddntm_json();
    let ctx = json!({ "keyAirports": ["KEWR"], "flightRules": "IFR" }).to_string();
    let items_json = unsafe {
        take_utf8_and_free(flightdeck_briefing_parse_ngb_json(
            sess,
            ngb.as_ptr(),
            ngb.len(),
            ctx.as_ptr(),
            ctx.len(),
        ))
    };
    let items: Value = serde_json::from_str(&items_json).unwrap_or_default();
    let plan_req = json!({
        "briefingId": "b-ffi-1",
        "title": "KEWR Area",
        "items": items,
        "route": [],
        "keyAirports": ["KEWR"],
        "cruiseAltitudeFt": 5500,
        "maxCandidates": 16
    })
    .to_string();
    let plan_json = unsafe {
        take_utf8_and_free(flightdeck_briefing_plan_tour_bundle_json(
            sess,
            plan_req.as_ptr(),
            plan_req.len(),
        ))
    };
    let plan: Value = serde_json::from_str(&plan_json).unwrap_or_default();
    let projected = plan.get("projected").cloned().unwrap_or(Value::Null);
    let key_mappings = plan
        .get("promptBundle")
        .and_then(|p| p.get("keyMappings"))
        .cloned()
        .unwrap_or(Value::Null);
    let first_is_runway = projected
        .as_array()
        .and_then(|a| a.first())
        .and_then(|p| p.get("anchor"))
        .and_then(|a| a.get("isRunwayAnchor"))
        .and_then(|v| v.as_bool());
    assert_eq!(first_is_runway, Some(true));

    verify_validate_and_tools(sess, &projected, &key_mappings);
    unsafe { flightdeck_session_free(sess) };
}

fn verify_validate_and_tools(
    sess: *mut flightdeck_core::FlightDeckSession,
    projected: &Value,
    key_mappings: &Value,
) {
    let val_req = json!({
        "briefingId": "b-ffi-1",
        "title": "KEWR Area",
        "provenance": "appleFoundationModel",
        "overallBriefing": "Newark runway closure active.",
        "rawStops": [{
            "phase": "departure",
            "title": "Newark Runway 11/29",
            "pilotTakeaway": "Runway 11/29 is closed at KEWR.",
            "itemIds": ["B1", "HALLUCINATED"],
            "cameraPreset": "runwayDetail"
        }],
        "keyMappings": key_mappings,
        "projected": projected
    })
    .to_string();
    let val_json = unsafe {
        take_utf8_and_free(flightdeck_briefing_validate_tour_json(
            val_req.as_ptr(),
            val_req.len(),
        ))
    };
    let tour: Value = serde_json::from_str(&val_json).unwrap_or_default();
    let stop_ids = tour
        .get("stops")
        .and_then(|s| s.as_array())
        .and_then(|a| a.first())
        .and_then(|s| s.get("itemIds"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    assert_eq!(stop_ids, vec![json!("!EWR 12/069")]);

    let tool_req = json!({
        "projected": projected,
        "keyMappings": key_mappings,
        "toolRequest": { "tool": "focus_briefing_item", "itemId": "B1", "cameraPreset": "runwayDetail" }
    })
    .to_string();
    let tool_json = unsafe {
        take_utf8_and_free(flightdeck_briefing_execute_tool_json(
            sess,
            tool_req.as_ptr(),
            tool_req.len(),
        ))
    };
    let tool_resp: Value = serde_json::from_str(&tool_json).unwrap_or_default();
    assert_eq!(
        tool_resp.get("focusedItemId").and_then(|v| v.as_str()),
        Some("!EWR 12/069")
    );

    let qa_req = json!({
        "projected": projected,
        "keyMappings": key_mappings,
        "question": "Which runway is closed at EWR?"
    })
    .to_string();
    let qa_json = unsafe {
        take_utf8_and_free(flightdeck_briefing_fallback_qa_json(
            sess,
            qa_req.as_ptr(),
            qa_req.len(),
        ))
    };
    let qa_resp: Value = serde_json::from_str(&qa_json).unwrap_or_default();
    assert_eq!(
        qa_resp.get("focusedItemId").and_then(|v| v.as_str()),
        Some("!EWR 12/069")
    );
}

#[test]
fn decode_aviation_text_json_handles_metar_and_taf() {
    let kind_m = "metar";
    let metar = "KBWI 150254Z 00000KT 2SM BR FEW002 OVC003 14/14 A2959";
    let fcat = "LIFR";
    let metar_json = unsafe {
        take_utf8_and_free(flightdeck_decode_aviation_text_json(
            kind_m.as_ptr(),
            kind_m.len(),
            metar.as_ptr(),
            metar.len(),
            fcat.as_ptr(),
            fcat.len(),
        ))
    };
    let m_val: Value = serde_json::from_str(&metar_json).unwrap_or_default();
    assert!(
        m_val
            .get("decodedText")
            .and_then(|v| v.as_str())
            .is_some_and(|s| s.contains("Calm") && s.contains("Mist"))
    );

    let kind_t = "taf";
    let taf = "TAF KBWI 150000Z 1500/1606 18008KT P6SM SCT040 FM150600 22012KT 3SM BR OVC012";
    let taf_json = unsafe {
        take_utf8_and_free(flightdeck_decode_aviation_text_json(
            kind_t.as_ptr(),
            kind_t.len(),
            taf.as_ptr(),
            taf.len(),
            ptr::null(),
            0,
        ))
    };
    let t_val: Value = serde_json::from_str(&taf_json).unwrap_or_default();
    let empty: Vec<Value> = Vec::new();
    let fields = t_val
        .get("fields")
        .and_then(|v| v.as_array())
        .unwrap_or(&empty);
    assert!(
        fields
            .iter()
            .any(|f| f.get("label").and_then(|v| v.as_str()) == Some("From 15/06:00Z"))
    );
}
