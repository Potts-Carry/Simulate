//! Unit tests for deterministic METAR/TAF/NOTAM decoding and partial/scheduled runway closures.

use flightdeck_briefing::{
    BriefingAttentionItem, BriefingFilterGroup, BriefingHazardCategory, BriefingItemFilter,
    BriefingRunwayClosureLine, BriefingSeverity, EmptyGeoLookup, build_geojson_with_sub,
    decode_metar_text, decode_taf_text, project_items,
};
use serde_json::Value;
use std::collections::HashSet;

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

    let standalone_metar = decode_metar_text(
        "KBWI 150254Z 00000KT 2SM BR FEW002 OVC003 14/14 A2959 RMK AO2",
        Some("LIFR"),
    );
    assert_eq!(standalone_metar.decoded_text, m.decoded_text);
    for expected_label in ["Wind", "Visibility", "Weather", "Ceiling", "Altimeter"] {
        assert_eq!(
            standalone_metar
                .fields
                .iter()
                .find(|f| f.label == expected_label),
            m.decoded_fields.iter().find(|f| f.label == expected_label),
        );
    }
}

#[test]
fn multi_period_taf_decoder_extracts_valid_window_fm_and_tempo() {
    let taf = decode_taf_text(
        "TAF KBWI 150000Z 1500/1606 18008KT P6SM SCT040 FM150600 22012G20KT 3SM BR OVC012 TEMPO 1506/1510 1SM FG OVC004",
    );
    assert!(
        taf.fields
            .iter()
            .any(|f| f.label == "Valid" && f.value.contains("Day 15 00:00Z"))
    );
    assert!(
        taf.fields
            .iter()
            .any(|f| f.label == "From 15/06:00Z" && f.value.contains("gusts 20 kt"))
    );
    assert!(
        taf.fields
            .iter()
            .any(|f| f.label.starts_with("Tempo 15/06Z") && f.value.contains("Fog"))
    );
}

fn sample_partial_smq_item() -> BriefingAttentionItem {
    BriefingAttentionItem {
        id: "!SMQ 03/006".to_owned(),
        category: BriefingHazardCategory::ClosedUnsafeNotam,
        severity: BriefingSeverity::Warning,
        code: "KSMQ".to_owned(),
        title: "SMQ 03/006".to_owned(),
        summary: "RWY 17/35 N 650FT CLSD".to_owned(),
        encoded_text: "!SMQ 03/006 KSMQ RWY 17/35 N 650FT CLSD 202503301841-PERM".to_owned(),
        plain_text: String::new(),
        flight_category: None,
        latitude_deg: Some(40.63),
        longitude_deg: Some(-74.6),
        geometry: None,
        altitude_label: None,
        notam_keyword: Some("RWY".to_owned()),
        sections: vec!["ddntm".to_owned()],
        altitude: None,
        passing: None,
        effective: None,
    }
}

#[test]
fn partial_runway_closure_emits_single_threshold_x_while_scheduled_emits_zero() {
    let item = sample_partial_smq_item();
    let groups: HashSet<_> = [BriefingFilterGroup::Notam].into_iter().collect();
    let filters: HashSet<_> = [BriefingItemFilter::Closed].into_iter().collect();
    let selected = HashSet::new();

    let active_partial = BriefingRunwayClosureLine {
        item_id: item.id.clone(),
        lon_a: -74.6,
        lat_a: 40.63,
        lon_b: -74.6,
        lat_b: 40.625,
        mark_ends: false,
        scheduled: false,
    };
    let geo_active: Value = serde_json::from_str(&build_geojson_with_sub(
        std::slice::from_ref(&item),
        &groups,
        &filters,
        &selected,
        None,
        &[active_partial],
        None,
    ))
    .unwrap_or_default();
    let empty: Vec<Value> = Vec::new();
    let px_count = geo_active
        .get("features")
        .and_then(|v| v.as_array())
        .unwrap_or(&empty)
        .iter()
        .filter(|f| {
            f.get("properties")
                .and_then(|p| p.get("kind"))
                .and_then(|k| k.as_str())
                == Some("runway_closed_partial_x")
        })
        .count();
    assert_eq!(px_count, 1);

    let scheduled_only = BriefingRunwayClosureLine {
        item_id: item.id.clone(),
        lon_a: -74.6,
        lat_a: 40.63,
        lon_b: -74.6,
        lat_b: 40.625,
        mark_ends: false,
        scheduled: true,
    };
    let geo_sched: Value = serde_json::from_str(&build_geojson_with_sub(
        std::slice::from_ref(&item),
        &groups,
        &filters,
        &selected,
        None,
        &[scheduled_only],
        None,
    ))
    .unwrap_or_default();
    let sched_x_count = geo_sched
        .get("features")
        .and_then(|v| v.as_array())
        .unwrap_or(&empty)
        .iter()
        .filter(|f| {
            matches!(
                f.get("properties")
                    .and_then(|p| p.get("kind"))
                    .and_then(|k| k.as_str()),
                Some("runway_closed_end" | "runway_closed_partial_x")
            )
        })
        .count();
    assert_eq!(sched_x_count, 0);
}
