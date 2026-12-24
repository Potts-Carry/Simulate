use serde_json::{Value, json};

use super::weather_feed;
use crate::{NgbParseContext, parse_attention_items};

/// What the feed says about a briefing with one area in `section`.
fn advisories(section: &str) -> Vec<Value> {
    let briefing = json!({ section: [{ "airmets": { "isEmpty": false, "list": [{
        "geometry": { "shape": [{ "point": [
            { "latitude": 41, "longitude": -75 }, { "latitude": 41, "longitude": -73 },
            { "latitude": 40, "longitude": -73 },
        ] }] },
        "text": { "encodedText": "FRZLVL 050-090" },
    }] } }] });
    let items = parse_attention_items(&briefing, &NgbParseContext::default());
    assert_eq!(items.len(), 1, "{section}");
    weather_feed(&items)
        .and_then(|feed| serde_json::from_str::<Value>(&feed).ok())
        .and_then(|feed| feed["advisories"].as_array().cloned())
        .unwrap_or_default()
}

#[test]
fn an_advisory_is_what_its_section_says_it_is() {
    for (section, kind) in [
        ("wst", "convective_sigmet"),
        ("ws", "sigmet"),
        ("cwa", "cwa"),
        ("gicing", "g_airmet"),
        ("gifr", "g_airmet"),
        ("gturblo", "g_airmet"),
        ("gturbhigh", "g_airmet"),
        ("gmtnobscn", "g_airmet"),
        ("gllws", "g_airmet"),
        ("gwindsgt30", "g_airmet"),
        ("icing", "airmet"),
        ("ifr", "airmet"),
        ("turbolo", "airmet"),
        ("volcanicAshAdvisory", "warning"),
        ("nhcbulletin", "warning"),
        ("sevwx", "warning"),
    ] {
        let advisories = advisories(section);
        assert_eq!(advisories.len(), 1, "{section}");
        assert_eq!(advisories[0]["kind"], kind, "{section}");
        assert_eq!(advisories[0]["ringLonLat"][0], json!([-75.0, 41.0]));
    }
}

#[test]
fn flow_control_is_not_weather() {
    assert!(advisories("flowControl").is_empty());
}

#[test]
fn an_observation_keeps_its_station_text_and_time() {
    let briefing = json!({ "metar": { "isEmpty": false, "metarSection": [{ "metars": [{
        "airportId": "KBWI",
        "geometry": { "location": { "latitude": 39.1754, "longitude": -76.6684 } },
        "currentMetar": {
            "condition": "LIFR",
            "text": { "encodedText": "KBWI 150254Z 2SM OVC003" },
        },
    }] }] } });
    let items = parse_attention_items(&briefing, &NgbParseContext::default());
    let feed: Value = serde_json::from_str(&weather_feed(&items).unwrap()).unwrap();
    let report = &feed["metars"][0];
    assert_eq!(report["station"], "KBWI");
    assert_eq!(report["rawText"], "KBWI 150254Z 2SM OVC003");
    assert_eq!(report["flightCategory"], "LIFR");
    assert_eq!(report["lat"], 39.1754);
}

#[test]
fn a_briefing_without_weather_feeds_nothing() {
    assert_eq!(weather_feed(&[]), None);
}
