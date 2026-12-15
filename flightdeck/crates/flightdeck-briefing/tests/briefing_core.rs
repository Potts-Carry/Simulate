//! Unit tests for Leidos NGB parsing, §5.7 severity, spatial anchoring, validation, and tools.

use flightdeck_briefing::{
    BriefingAirportInfo, BriefingFilterGroup, BriefingFlightRules, BriefingGeoLookup,
    BriefingHazardCategory, BriefingItemFilter, BriefingRouteWaypoint, BriefingRunwaySegment,
    BriefingSeverity, BriefingToolExecutor, BriefingToolRequest, BriefingTourProvenance,
    NgbParseContext, RawTourStopDraft, anchor_item, build_geojson, build_prompt_bundle,
    parse_attention_items, parse_hundreds, project_items, validate_and_ground_tour,
};
use serde_json::json;
use std::collections::HashSet;

struct MockLookup;

impl BriefingGeoLookup for MockLookup {
    fn lookup_airport(&self, code: &str) -> Option<BriefingAirportInfo> {
        let up = code.to_ascii_uppercase();
        if up == "KEWR" || up == "EWR" {
            return Some(BriefingAirportInfo {
                code: "KEWR".to_owned(),
                name: "Newark Liberty Intl".to_owned(),
                latitude_deg: 40.6895,
                longitude_deg: -74.1745,
                elevation_m: 5.5,
                towered: true,
                runways: vec!["04L/22R".to_owned(), "11/29".to_owned()],
                runway_segments: vec![BriefingRunwaySegment {
                    end_a: "11".to_owned(),
                    lon_a: -74.1850,
                    lat_a: 40.6920,
                    end_b: "29".to_owned(),
                    lon_b: -74.1650,
                    lat_b: 40.6870,
                    length_m: 2073.0,
                }],
            });
        }
        None
    }

    fn lookup_point(&self, code: &str) -> Option<(f64, f64)> {
        (code.eq_ignore_ascii_case("SBJ")).then_some((40.583, -74.742))
    }
}

fn sample_ddntm_and_ntm_ngb() -> serde_json::Value {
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
        },
        "ntmrwy": {
            "notamSection": [{
                "notamRecord": [
                    {
                        "notamLocation": "EWR",
                        "notamNumber": "12/069",
                        "notamKeyword": "RWY_NOTAM_KEYWORD",
                        "encodedText": "!EWR 12/069 EWR RWY 11/29 CLSD",
                        "plainText": "Newark RWY 11/29 closed"
                    },
                    {
                        "notamLocation": "TEB",
                        "notamNumber": "12/010",
                        "notamKeyword": "RWY_NOTAM_KEYWORD",
                        "encodedText": "!TEB 12/010 TEB RWY 06/24 CLSD",
                        "plainText": "Teterboro RWY 06/24 closed"
                    }
                ]
            }]
        },
        "ntmgenfdc": {
            "notamRecord": [{
                "notamLocation": "FDC",
                "notamNumber": "6/6175",
                "encodedText": "!FDC 6/6175 ZDC FI/T IAP KILG",
                "plainText": "Procedure amendment"
            }]
        },
        "customUnknownFeed": { "note": "Something new from Leidos" }
    })
}

#[test]
fn ddntm_and_ntm_deduplicate_and_grade_severity() {
    let ngb = sample_ddntm_and_ntm_ngb();
    let ctx = NgbParseContext {
        key_airports: vec!["KEWR".to_owned(), "KAGC".to_owned()],
        flight_rules: Some(BriefingFlightRules::Ifr),
    };
    let items = parse_attention_items(&ngb, &ctx);

    let ewr = items.iter().find(|i| i.id == "!EWR 12/069");
    assert_eq!(ewr.map(|i| i.severity), Some(BriefingSeverity::Warning));
    assert_eq!(
        ewr.map(|i| i.category),
        Some(BriefingHazardCategory::ClosedUnsafeNotam)
    );
    assert_eq!(items.iter().filter(|i| i.id == "!EWR 12/069").count(), 1);

    let teb = items.iter().find(|i| i.id == "!TEB 12/010");
    assert_eq!(teb.map(|i| i.severity), Some(BriefingSeverity::Advisory));

    let fdc = items.iter().find(|i| i.id == "!FDC 6/6175");
    assert_eq!(fdc.map(|i| i.severity), Some(BriefingSeverity::Info));

    let unk = items.iter().find(|i| i.id == "unclassified-customUnknownFeed");
    assert_eq!(unk.map(|i| i.severity), Some(BriefingSeverity::Caution));
    assert_eq!(
        unk.map(|i| i.category),
        Some(BriefingHazardCategory::Unclassified)
    );
}

#[test]
fn anchor_matches_runway_segment_and_route_projection() {
    let ngb = json!({
        "ddntm": {
            "closedUnsafeNotam": [{
                "location": "EWR",
                "notamRecord": [{
                    "notamLocation": "EWR",
                    "notamNumber": "12/069",
                    "notamKeyword": "RWY_NOTAM_KEYWORD",
                    "encodedText": "!EWR 12/069 EWR RWY 11/29 CLSD",
                    "plainText": "EWR RWY 11/29 CLSD"
                }]
            }]
        }
    });
    let ctx = NgbParseContext {
        key_airports: vec!["KEWR".to_owned()],
        flight_rules: Some(BriefingFlightRules::Ifr),
    };
    let items = parse_attention_items(&ngb, &ctx);
    let Some(item) = items.first() else {
        panic!("expected parsed item");
    };
    let Some(anch) = anchor_item(item, &MockLookup) else {
        panic!("expected runway anchor");
    };
    assert!(anch.is_runway_anchor);
    assert_eq!(anch.matched_runway_label.as_deref(), Some("11/29"));
    assert!((anch.latitude_deg - 40.6895).abs() < 0.01);

    let route = vec![
        BriefingRouteWaypoint {
            ident: "KEWR".to_owned(),
            latitude_deg: 40.6895,
            longitude_deg: -74.1745,
        },
        BriefingRouteWaypoint {
            ident: "SBJ".to_owned(),
            latitude_deg: 40.583,
            longitude_deg: -74.742,
        },
    ];
    let projected = project_items(&items, &route, &["KEWR".to_owned()], Some(8000), &MockLookup);
    assert_eq!(projected.len(), 1);
    if let Some(first) = projected.first() {
        assert!(first.factual_badges.iter().any(|b| b == "RWY 11/29"));
        assert!(first.factual_badges.iter().any(|b| b == "CLSD"));
    }
}

#[test]
fn prompt_bundle_short_keys_and_validator_reject_hallucinations_and_restore_omitted() {
    let ngb = json!({
        "ddntm": {
            "closedUnsafeNotam": [{
                "location": "EWR",
                "notamRecord": [{
                    "notamLocation": "EWR",
                    "notamNumber": "12/069",
                    "notamKeyword": "RWY_NOTAM_KEYWORD",
                    "encodedText": "!EWR 12/069 EWR RWY 11/29 CLSD"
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
                        "text": { "encodedText": "KAGC 141853Z 27012KT 1/2SM FG OVC002" }
                    }
                }]
            }]
        }
    });
    let ctx = NgbParseContext {
        key_airports: vec!["KEWR".to_owned(), "KAGC".to_owned()],
        flight_rules: Some(BriefingFlightRules::Ifr),
    };
    let items = parse_attention_items(&ngb, &ctx);
    let projected = project_items(&items, &[], &ctx.key_airports, None, &MockLookup);
    let bundle = build_prompt_bundle("b-1", "KEWR -> KAGC", &projected, 20);
    assert_eq!(bundle.short_keys, vec!["B1", "B2"]);

    let raw_stops = vec![RawTourStopDraft {
        phase: "departure".to_owned(),
        title: "EWR Runway Closure".to_owned(),
        pilot_takeaway: "Runway 11/29 is closed at Newark.".to_owned(),
        item_ids: vec!["B1".to_owned(), "B99".to_owned(), "!FAKE 1/2".to_owned()],
        camera_preset: "runwayDetail".to_owned(),
    }];
    let grounded = validate_and_ground_tour(
        "b-1",
        "KEWR -> KAGC",
        BriefingTourProvenance::AppleFoundationModel,
        "Runway closed at departure and LIFR at destination.",
        &raw_stops,
        &bundle.key_mappings,
        &projected,
    );
    assert_eq!(
        grounded.provenance,
        BriefingTourProvenance::AppleFoundationModel
    );
    let all_ids: Vec<&str> = grounded
        .stops
        .iter()
        .flat_map(|s| s.item_ids.iter().map(String::as_str))
        .collect();
    assert!(!all_ids.contains(&"B99"));
    assert!(!all_ids.contains(&"!FAKE 1/2"));
    assert!(all_ids.contains(&"!EWR 12/069"));
    assert!(all_ids.contains(&"metar-KAGC"));
}

#[test]
fn geojson_and_tools_respect_selection_and_focus() {
    let ngb = json!({
        "metar": {
            "isEmpty": false,
            "metarSection": [{
                "metars": [{
                    "airportId": "KAGC",
                    "geometry": { "location": { "latitude": 40.3544, "longitude": -79.9302 } },
                    "currentMetar": {
                        "condition": "IFR",
                        "text": { "encodedText": "KAGC 141853Z 27010KT 2SM BR OVC006" }
                    }
                }]
            }]
        }
    });
    let items = parse_attention_items(&ngb, &NgbParseContext::default());
    let projected = project_items(&items, &[], &["KAGC".to_owned()], None, &MockLookup);
    let mut selected = HashSet::new();
    selected.insert("metar-KAGC".to_owned());
    let groups: HashSet<_> = [
        BriefingFilterGroup::Tfr,
        BriefingFilterGroup::Notam,
        BriefingFilterGroup::Weather,
        BriefingFilterGroup::Metar,
    ]
    .into_iter()
    .collect();
    let filters: HashSet<_> = [
        BriefingItemFilter::Closed,
        BriefingItemFilter::Tfr,
        BriefingItemFilter::Areas,
        BriefingItemFilter::Airport,
        BriefingItemFilter::Obstacles,
        BriefingItemFilter::Weather,
    ]
    .into_iter()
    .collect();
    let geojson_str = build_geojson(&items, &groups, &filters, &selected, &[], None);
    let geo: serde_json::Value = serde_json::from_str(&geojson_str).unwrap_or_default();
    let is_sel = geo
        .get("features")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|f| f.get("properties"))
        .and_then(|p| p.get("is_selected"))
        .and_then(|v| v.as_bool());
    assert_eq!(is_sel, Some(true));

    let exec = BriefingToolExecutor::new(&projected, &[], &MockLookup);
    let resp = exec.execute(&BriefingToolRequest::FocusBriefingItem {
        item_id: "metar-KAGC".to_owned(),
        camera_preset: Some("airspaceOverview".to_owned()),
    });
    assert_eq!(resp.focused_item_id.as_deref(), Some("metar-KAGC"));
    assert_eq!(parse_hundreds("050-090"), (Some(5000), Some(9000)));
}
