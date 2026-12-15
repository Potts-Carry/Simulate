//! Unit tests for Leidos NGB parsing, §5.7 severity, anchoring, runway adequacy, chapters, and tools.

use flightdeck_briefing::{
    BriefingAirportInfo, BriefingAttentionItem, BriefingFilterGroup, BriefingFlightRules,
    BriefingGeoLookup, BriefingHazardCategory, BriefingItemFilter, BriefingRouteWaypoint,
    BriefingRunwayClosureLine, BriefingRunwaySegment, BriefingSeverity, BriefingToolExecutor,
    BriefingToolRequest, BriefingTourProvenance, EmptyGeoLookup, NgbParseContext, RawTourStopDraft,
    anchor_item, assess_airport_runway_adequacy, build_geojson_with_sub, build_prompt_bundle,
    build_prompt_bundle_with_runways, decode_metar_text, decode_taf_text,
    is_special_security_airspace, parse_attention_items, parse_hundreds, project_items,
    validate_and_ground_tour,
};
use serde_json::{Value, json};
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
        if up == "KBWI" || up == "BWI" {
            return Some(BriefingAirportInfo {
                code: "KBWI".to_owned(),
                name: "Baltimore/Washington Intl".to_owned(),
                latitude_deg: 39.1754,
                longitude_deg: -76.6684,
                elevation_m: 44.5,
                towered: true,
                runways: vec!["10/28".to_owned(), "15R/33L".to_owned()],
                runway_segments: vec![
                    BriefingRunwaySegment {
                        end_a: "10".to_owned(),
                        lon_a: -76.685,
                        lat_a: 39.176,
                        end_b: "28".to_owned(),
                        lon_b: -76.648,
                        lat_b: 39.174,
                        length_m: 3201.0,
                    },
                    BriefingRunwaySegment {
                        end_a: "15R".to_owned(),
                        lon_a: -76.682,
                        lat_a: 39.185,
                        end_b: "33L".to_owned(),
                        lon_b: -76.662,
                        lat_b: 39.163,
                        length_m: 2896.0,
                    },
                ],
            });
        }
        None
    }

    fn lookup_point(&self, code: &str) -> Option<(f64, f64)> {
        (code.eq_ignore_ascii_case("SBJ")).then_some((40.583, -74.742))
    }
}

fn sample_ddntm_and_ntm_ngb() -> Value {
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

fn build_corridor_with_uoa_and_tier0(uoa_count: usize) -> Value {
    let mut uoa_list = Vec::with_capacity(uoa_count);
    for idx in 0..uoa_count {
        let lat = 40.55 - (idx as f64) * 0.04;
        let lon = -74.3 - (idx as f64) * 0.07;
        let num = idx.wrapping_add(10);
        uoa_list.push(json!({
            "text": {
                "encodedText": format!("!EWR 12/{num:03} EWR_12/{num:03} UAS WI 1NM"),
                "plainText": format!("UAS operating area #{idx} SFC to 400ft AGL")
            },
            "geometry": { "center": { "latitude": lat, "longitude": lon }, "radius": 1852.0 },
            "altitudeRange": { "minimum": 0, "maximum": 400, "qualifier": "AGL" }
        }));
    }
    json!({
        "ddntm": {
            "closedUnsafeNotam": [{
                "location": "BWI",
                "notamRecord": [{
                    "notamLocation": "BWI",
                    "notamNumber": "12/071",
                    "notamKeyword": "RWY_NOTAM_KEYWORD",
                    "encodedText": "!BWI 12/071 BWI RWY 15R/33L CLSD",
                    "plainText": "Runway 15R/33L closed Dec 15, 2026"
                }]
            }]
        },
        "uoa": { "isEmpty": false, "uasOperatingAreaList": uoa_list },
        "ntmairspace": {
            "notamRecord": [{
                "notamLocation": "DCA",
                "notamNumber": "09/139",
                "notamKeyword": "AIRSPACE_NOTAM_KEYWORD",
                "encodedText": "!DCA 09/139 ZDC AIRSPACE SPECIAL SECURITY INSTRUCTIONS WASHINGTON SFRA",
                "plainText": "Washington DC Special Flight Rules Area airspace restrictions."
            }]
        },
        "metar": {
            "isEmpty": false,
            "metarSection": [{
                "metars": [
                    {
                        "airportId": "KBWI",
                        "geometry": { "location": { "latitude": 39.1754, "longitude": -76.6684 } },
                        "currentMetar": { "condition": "LIFR", "text": { "encodedText": "KBWI 150254Z 00000KT 2SM BR OVC003" } }
                    },
                    {
                        "airportId": "KILG",
                        "geometry": { "location": { "latitude": 39.6787, "longitude": -75.6065 } },
                        "currentMetar": { "condition": "IFR", "text": { "encodedText": "KILG 150251Z 04008KT 2SM OVC007" } }
                    }
                ]
            }]
        }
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
    assert_eq!(ewr.map(|i| i.category), Some(BriefingHazardCategory::ClosedUnsafeNotam));
    assert_eq!(items.iter().filter(|i| i.id == "!EWR 12/069").count(), 1);
    assert_eq!(items.iter().find(|i| i.id == "!TEB 12/010").map(|i| i.severity), Some(BriefingSeverity::Advisory));
    assert_eq!(items.iter().find(|i| i.id == "!FDC 6/6175").map(|i| i.severity), Some(BriefingSeverity::Info));
    assert_eq!(items.iter().find(|i| i.id == "unclassified-customUnknownFeed").map(|i| i.severity), Some(BriefingSeverity::Caution));
}

#[test]
fn anchor_keeps_weather_north_up_while_aligning_runway() {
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
                    "airportId": "KBWI",
                    "geometry": { "location": { "latitude": 39.1754, "longitude": -76.6684 } },
                    "currentMetar": { "condition": "LIFR", "text": { "encodedText": "KBWI 150254Z 2SM OVC003" } }
                }]
            }]
        }
    });
    let ctx = NgbParseContext {
        key_airports: vec!["KEWR".to_owned(), "KBWI".to_owned()],
        flight_rules: Some(BriefingFlightRules::Ifr),
    };
    let items = parse_attention_items(&ngb, &ctx);
    let route = vec![
        BriefingRouteWaypoint { ident: "KEWR".to_owned(), latitude_deg: 40.6895, longitude_deg: -74.1745 },
        BriefingRouteWaypoint { ident: "KBWI".to_owned(), latitude_deg: 39.1754, longitude_deg: -76.6684 },
    ];
    let projected = project_items(&items, &route, &ctx.key_airports, Some(6500), &MockLookup);
    let rwy = projected.iter().find(|p| p.item.id == "!EWR 12/069").and_then(|p| p.anchor.as_ref());
    assert!(rwy.is_some_and(|a| a.is_runway_anchor && a.preferred_bearing_deg.is_some()));

    let metar = projected.iter().find(|p| p.item.id == "metar-KBWI").and_then(|p| p.anchor.as_ref());
    assert!(metar.is_some_and(|a| a.preferred_bearing_deg.is_none()));
    assert!(items.first().and_then(|i| anchor_item(i, &MockLookup)).is_some());
}

#[test]
fn busy_corridor_preserves_tier0_clusters_chapters_and_checks_runway_adequacy() {
    let ngb = build_corridor_with_uoa_and_tier0(28);
    let ctx = NgbParseContext {
        key_airports: vec!["KEWR".to_owned(), "KBWI".to_owned()],
        flight_rules: Some(BriefingFlightRules::Ifr),
    };
    let items = parse_attention_items(&ngb, &ctx);
    let route = vec![
        BriefingRouteWaypoint { ident: "KEWR".to_owned(), latitude_deg: 40.6895, longitude_deg: -74.1745 },
        BriefingRouteWaypoint { ident: "KBWI".to_owned(), latitude_deg: 39.1754, longitude_deg: -76.6684 },
    ];
    let projected = project_items(&items, &route, &ctx.key_airports, Some(6500), &MockLookup);
    let bundle = build_prompt_bundle_with_runways("b-v2", "KEWR -> KBWI", &projected, &ctx.key_airports, Some(8000), &MockLookup, 16);

    // Tier-0 items MUST survive truncation at limit=16 even with 28 earlier UAS areas.
    let mapped_ids: Vec<&str> = bundle.key_mappings.iter().map(|m| m.item_id.as_str()).collect();
    assert!(mapped_ids.contains(&"!BWI 12/071"));
    assert!(mapped_ids.contains(&"!DCA 09/139"));
    assert!(mapped_ids.contains(&"metar-KBWI"));
    assert!(bundle.fact_sheet.chars().count() <= 1_100);
    assert!(bundle.fact_sheet.contains("BWI"));
    assert!(bundle.fact_sheet.contains("DCA"));

    // Clustered stops: 28 UAS + 2 METAR + BWI closure + DCA SFRA should compress to <= 8 chapters.
    let stops = &bundle.fallback_tour.stops;
    assert!(stops.len() <= 8, "expected clustered stops <= 8, got {}", stops.len());
    assert!(stops.iter().any(|s| s.id == "wx-surface-overview" && s.force_north_up && s.item_ids.len() == 2));
    assert!(stops.iter().any(|s| s.id.starts_with("tfr-sec-") && s.force_north_up));

    // Deterministic runway adequacy on KBWI (15R/33L closed, 10/28 = ~10,502 ft remains open).
    let adeq = assess_airport_runway_adequacy("KBWI", &items, &MockLookup, Some(8000));
    assert!(adeq.as_ref().is_some_and(|a| a.open_runway_count == 1 && a.closed_runway_count == 1 && a.meets_required_length == Some(true)));

    // Tool search with "closed" must prioritize Tier-0 BWI runway closure ahead of UAS list.
    let exec = BriefingToolExecutor::new(&projected, &bundle.key_mappings, &MockLookup);
    let resp = exec.execute(&BriefingToolRequest::QueryBriefingItems {
        phase: None,
        category: None,
        min_severity: None,
        keyword: Some("closed".to_owned()),
        altitude_ft: None,
    });
    assert!(resp.output_text.contains("!BWI 12/071"));
    assert!(
        items
            .iter()
            .find(|i| i.id == "!DCA 09/139")
            .is_some_and(is_special_security_airspace)
    );
}

#[test]
fn validator_and_geojson_handle_subselection_and_three_x_markers() {
    let ngb = sample_ddntm_and_ntm_ngb();
    let ctx = NgbParseContext { key_airports: vec!["KEWR".to_owned()], flight_rules: Some(BriefingFlightRules::Ifr) };
    let items = parse_attention_items(&ngb, &ctx);
    let projected = project_items(&items, &[], &ctx.key_airports, None, &MockLookup);
    let bundle = build_prompt_bundle("b-1", "KEWR", &projected, 16);

    let raw_stops = vec![RawTourStopDraft {
        phase: "departure".to_owned(),
        title: "EWR Runway Closure".to_owned(),
        pilot_takeaway: "Runway 11/29 closed.".to_owned(),
        item_ids: vec!["B1".to_owned(), "B99".to_owned()],
        camera_preset: "runwayDetail".to_owned(),
    }];
    let grounded = validate_and_ground_tour(
        "b-1",
        "KEWR",
        BriefingTourProvenance::AppleFoundationModel,
        "Runway 11/29 closed at KEWR.",
        &raw_stops,
        &bundle.key_mappings,
        &projected,
    );
    assert_eq!(
        grounded.stops.first().map(|s| s.item_ids.as_slice()),
        Some(["!EWR 12/069".to_owned()].as_slice())
    );

    let groups: HashSet<_> = [BriefingFilterGroup::Notam].into_iter().collect();
    let filters: HashSet<_> = [BriefingItemFilter::Closed].into_iter().collect();
    let mut selected = HashSet::new();
    selected.insert("!EWR 12/069".to_owned());
    let closures = vec![BriefingRunwayClosureLine {
        item_id: "!EWR 12/069".to_owned(),
        lon_a: -74.185,
        lat_a: 40.692,
        lon_b: -74.165,
        lat_b: 40.687,
        mark_ends: true,
        scheduled: false,
    }];
    let geo_str = build_geojson_with_sub(&items, &groups, &filters, &selected, Some("!EWR 12/069"), &closures, None);
    let geo: Value = serde_json::from_str(&geo_str).unwrap_or_default();
    let x_count = geo
        .get("features")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter(|f| {
                    f.get("properties")
                        .and_then(|p| p.get("kind"))
                        .and_then(|k| k.as_str())
                        == Some("runway_closed_end")
                })
                .count()
        })
        .unwrap_or(0);
    assert_eq!(x_count, 3);
    let sub_sel = geo
        .get("features")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|f| f.get("properties"))
        .and_then(|p| p.get("sub_selected"))
        .and_then(|v| v.as_bool());
    assert_eq!(sub_sel, Some(true));
    assert_eq!(parse_hundreds("050-090"), (Some(5000), Some(9000)));
}

#[test]
fn deterministic_metar_and_notam_decoder_populates_fields() {
    let metar_item = BriefingAttentionItem {
        id: "metar-KBWI".to_owned(),
        category: BriefingHazardCategory::Metar,
        severity: BriefingSeverity::Warning,
        code: "KBWI".to_owned(),
        title: "KBWI METAR · LIFR".to_owned(),
        summary: "KBWI 150254Z 00000KT 2SM BR FEW002 OVC003 14/14 A2959".to_owned(),
        encoded_text: "KBWI 150254Z 00000KT 2SM BR FEW002 OVC003 14/14 A2959 RMK AO2".to_owned(),
        plain_text: "KBWI 150254Z 00000KT 2SM BR FEW002 OVC003 14/14 A2959 RMK AO2".to_owned(),
        flight_category: Some("LIFR".to_owned()),
        latitude_deg: Some(39.1754),
        longitude_deg: Some(-76.6684),
        geometry: None,
        altitude_label: None,
        notam_keyword: None,
        sections: vec!["metar".to_owned()],
        altitude: None,
        passing: None,
        effective: None,
    };
    let notam_item = BriefingAttentionItem {
        id: "!BWI 12/071".to_owned(),
        category: BriefingHazardCategory::ClosedUnsafeNotam,
        severity: BriefingSeverity::Warning,
        code: "KBWI".to_owned(),
        title: "!BWI 12/071".to_owned(),
        summary: "RWY 15R/33L CLSD".to_owned(),
        encoded_text: "!BWI 12/071 BWI RWY 15R/33L CLSD WIP DLY".to_owned(),
        plain_text: String::new(),
        flight_category: None,
        latitude_deg: Some(39.1754),
        longitude_deg: Some(-76.6684),
        geometry: None,
        altitude_label: None,
        notam_keyword: Some("RWY".to_owned()),
        sections: vec!["ddntm".to_owned()],
        altitude: None,
        passing: None,
        effective: None,
    };
    let projected = project_items(&[metar_item, notam_item], &[], &[], None, &EmptyGeoLookup);
    let m = projected.first().expect("metar projected");
    let find_val = |label: &str| -> Option<&str> {
        m.decoded_fields
            .iter()
            .find(|f| f.label == label)
            .map(|f| f.value.as_str())
    };
    assert_eq!(find_val("Wind"), Some("Calm"));
    assert_eq!(find_val("Visibility"), Some("2 SM"));
    assert_eq!(find_val("Weather"), Some("Mist"));
    assert_eq!(find_val("Ceiling"), Some("300 ft AGL"));
    assert_eq!(find_val("Altimeter"), Some("29.59 inHg"));
    assert!(m.decoded_text.contains("Calm"));
    assert!(m.decoded_text.contains("Mist"));

    let n = projected.get(1).expect("notam projected");
    assert!(
        n.decoded_text
            .contains("Runway 15R/33L Closed Work in Progress Daily"),
        "unexpected decoded_text: {}",
        n.decoded_text
    );

    // Single source of truth parity: standalone decode_metar_text == projected METAR decoded fields
    let standalone_metar = decode_metar_text(
        "KBWI 150254Z 00000KT 2SM BR FEW002 OVC003 14/14 A2959 RMK AO2",
        Some("LIFR"),
    );
    assert_eq!(standalone_metar.decoded_text, m.decoded_text);
    for expected_label in ["Wind", "Visibility", "Weather", "Ceiling", "Altimeter"] {
        assert_eq!(
            standalone_metar.fields.iter().find(|f| f.label == expected_label),
            m.decoded_fields.iter().find(|f| f.label == expected_label),
        );
    }
}

#[test]
fn multi_period_taf_decoder_extracts_valid_window_fm_and_tempo() {
    let taf = decode_taf_text(
        "TAF KBWI 150000Z 1500/1606 18008KT P6SM SCT040 FM150600 22012G20KT 3SM BR OVC012 TEMPO 1506/1510 1SM FG OVC004",
    );
    assert!(taf.fields.iter().any(|f| f.label == "Valid" && f.value.contains("Day 15 00:00Z")));
    assert!(taf.fields.iter().any(|f| f.label == "From 15/06:00Z" && f.value.contains("gusts 20 kt")));
    assert!(taf.fields.iter().any(|f| f.label.starts_with("Tempo 15/06Z") && f.value.contains("Fog")));
}
