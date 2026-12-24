//! Integration tests for briefing weather on the map, terrain colours and the airport of landing.

use core::slice;

use flightdeck_ffi::*;
use serde_json::{Value, json};

const NOW_S: i64 = 1_798_000_000;

fn text(buf: FlightDeckByteBuffer) -> String {
    if buf.ptr.is_null() {
        return String::new();
    }
    let bytes = unsafe { slice::from_raw_parts(buf.ptr, buf.len) }.to_vec();
    unsafe { flightdeck_byte_buffer_free(buf) };
    String::from_utf8(bytes).unwrap_or_default()
}

fn advisory(id: &str, title: &str, section: &str, west_deg: f64) -> Value {
    json!({
        "id": id, "category": "weatherAdvisory", "severity": "caution",
        "code": id, "title": title, "summary": "", "encodedText": "", "plainText": "",
        "geometry": { "polygon": { "ringLonLat": [
            [west_deg, 40.0], [west_deg + 1.0, 40.0], [west_deg + 1.0, 41.0], [west_deg, 40.0],
        ] } },
        "sections": [section],
        "effective": { "start": NOW_S - 600, "end": NOW_S + 7_200 },
    })
}

#[test]
fn briefing_advisories_reach_the_map_under_their_own_names() {
    let session = flightdeck_session_new_on(0);
    let items = json!([
        advisory("G1", "G-AIRMET Icing G1", "gicing", -75.0),
        advisory("A1", "AIRMET Icing A1", "icing", -78.0),
        advisory("C1", "Center Weather Advisory C1", "cwa", -81.0),
        advisory("F1", "Flow control F1", "flowControl", -84.0),
        advisory("S1", "Severe weather S1", "sevwx", -87.0),
    ])
    .to_string();
    let taken = unsafe {
        flightdeck_airmass_ingest_briefing_json(session, items.as_ptr(), items.len(), NOW_S, 1)
    };
    assert_eq!(taken, 4);
    let map: Value = serde_json::from_str(&text(unsafe {
        flightdeck_airmass_advisories_geojson(session, NOW_S, 6.0, false, true, false)
    }))
    .unwrap();
    let mut drawn: Vec<[&str; 3]> = map["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|area| {
            ["id", "advisory_type", "severity"]
                .map(|key| area["properties"][key].as_str().unwrap_or_default())
        })
        .collect();
    drawn.sort_unstable();
    assert_eq!(
        drawn,
        [
            ["A1", "airmet", "caution"],
            ["C1", "cwa", "caution"],
            ["G1", "g_airmet", "caution"],
            ["S1", "warning", "warning"],
        ]
    );
    unsafe { flightdeck_session_free(session) };
}

#[test]
fn the_airport_of_landing_needs_no_plan() {
    let session = flightdeck_session_new_on(0);
    let near = |lat_deg, lon_deg| {
        text(unsafe {
            flightdeck_session_nearest_airport_ident(session, lat_deg, lon_deg, NOW_S as f64)
        })
    };
    assert_eq!(near(39.1295, -75.4660), "KDOV");
    assert_eq!(near(35.0, -40.0), "");
    unsafe { flightdeck_session_free(session) };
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
