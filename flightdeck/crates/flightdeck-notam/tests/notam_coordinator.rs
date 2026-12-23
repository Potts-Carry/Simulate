//! Unit & integration tests for canonical keys, multi-source fusion, tombstones, and DOM/ICAO twins.

use flightdeck_briefing::{
    BriefingAttentionItem, BriefingGeometry, BriefingHazardCategory, BriefingPassing,
    BriefingSeverity,
};
use flightdeck_map::airspace::query::{GeoBounds, InspectedAirspaceHit};
use flightdeck_notam::{
    BriefingArchiveEntry, BriefingItemStatusBadge, CanonicalKey, EUROCONTROL_EAD, FAA_GRAPHIC_TFR,
    FAA_NMS, NotamCoordinator, parse_canonical_key,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use world_core::{DecimalYear, GeodeticPosition};

const CAPE_XML: &str = include_str!("../../flightdeck-map/src/airspace/tfr/tests/cape.xml");
const CAPE_START: i64 = 1_797_670_140; // 2026-12-19T08:49:00Z

fn tfr_index(ids: &[&str]) -> String {
    let list: Vec<Value> = ids
        .iter()
        .map(|id| {
            json!({
                "notam_id": id,
                "facility": "ZMA",
                "type": "SPACE OPERATIONS",
                "mod_abs_time": "202612160158"
            })
        })
        .collect();
    Value::Array(list).to_string()
}

fn cape_nms_tfr_envelope(as_of: &str, updated: &str, cancelled: bool) -> String {
    json!({
        "as_of_utc": as_of,
        "cursor_utc": updated,
        "delta": false,
        "stale": false,
        "cache_age_s": 5,
        "source": "faa_nms",
        "sources": ["faa_nms"],
        "coverage": "complete",
        "upstream_status": "ok",
        "items": [{
            "nms_id": "NMS_ID_63491",
            "notam_id": "FDC 6/3491",
            "canonical_key": "fdc:6/3491",
            "sources": ["faa_nms"],
            "accountability": "ZMA",
            "location": "ZMA",
            "classification": "FDC",
            "keyword": "TFR",
            "severity": "warning",
            "effective_start_utc": "2026-12-19T08:49:00Z",
            "effective_end_utc": "2026-12-19T12:16:00Z",
            "schedule_text": "2612190849-2612191216",
            "cancelled": cancelled,
            "lower_ft": 0,
            "lower_altitude_datum": "sfc",
            "upper_ft": 18000,
            "altitude_datum": "fl",
            "text": "AIRSPACE CAPE CANAVERAL LAUNCH OPERATIONS HAZARDOUS AREA",
            "raw_text": "!FDC 6/3491 ZMA FL AIRSPACE CAPE CANAVERAL LAUNCH OPERATIONS",
            "plain_text": "Cape Canaveral Falcon 9 launch exclusion area.",
            "geometry": {
                "type": "Point",
                "coordinates": [-80.58, 28.6],
                "circle_m": 18520.0
            },
            "last_updated_utc": updated
        }],
        "tombstones": []
    })
    .to_string()
}

fn cape_briefing_entry(briefing_id: &str, with_passing: bool) -> BriefingArchiveEntry {
    BriefingArchiveEntry {
        briefing_id: briefing_id.into(),
        route_fingerprint: "KDAB->KPBI".into(),
        pdf_path: Some(format!("Caches/briefings/{briefing_id}.pdf")),
        fetched_utc_s: CAPE_START,
        items: vec![BriefingAttentionItem {
            id: "tfr-0-6/3491".into(),
            category: BriefingHazardCategory::Tfr,
            severity: BriefingSeverity::Warning,
            code: "ZMA".into(),
            title: "Cape Canaveral Space Ops".into(),
            summary: "Space Ops TFR".into(),
            encoded_text: "!FDC 6/3491".into(),
            plain_text: String::new(),
            flight_category: None,
            latitude_deg: Some(28.6),
            longitude_deg: Some(-80.58),
            geometry: Some(BriefingGeometry::Circle {
                center_latitude_deg: 28.6,
                center_longitude_deg: -80.58,
                radius_nm: 10.0,
            }),
            altitude_label: Some("SFC-FL180".into()),
            notam_keyword: Some("TFR".into()),
            sections: vec!["tfr".into()],
            altitude: None,
            passing: with_passing.then_some(BriefingPassing {
                earliest: CAPE_START as f64,
                latest: (CAPE_START + 1800) as f64,
                earliest_latitude_deg: None,
                earliest_longitude_deg: None,
                latest_latitude_deg: None,
                latest_longitude_deg: None,
                summary: Some("Crossing TFR 09:00-09:15Z along V3".into()),
            }),
            effective: None,
        }],
        digest: None,
    }
}

fn cape_tombstone_json() -> String {
    json!({
        "as_of_utc": "2026-12-19T08:51:00Z",
        "cursor_utc": "2026-12-19T08:51:00Z",
        "delta": true,
        "stale": false,
        "cache_age_s": 0,
        "source": "faa_nms",
        "sources": ["faa_nms"],
        "coverage": "complete",
        "upstream_status": "ok",
        "items": [],
        "tombstones": [{
            "notam": {
                "nms_id": "NMS_ID_63491",
                "notam_id": "FDC 6/3491",
                "canonical_key": "fdc:6/3491",
                "accountability": "ZMA",
                "location": "ZMA",
                "classification": "FDC",
                "keyword": "TFR",
                "severity": "warning",
                "effective_start_utc": "2026-12-19T08:49:00Z",
                "cancelled": true,
                "last_updated_utc": "2026-12-19T08:51:00Z"
            },
            "cancelled_at_utc": "2026-12-19T08:51:00Z",
            "replaced_by": "FDC 6/3499"
        }]
    })
    .to_string()
}

#[test]
fn canonical_keys_normalize_all_variants_and_word_orders() {
    assert_eq!(
        parse_canonical_key("!FDC 6/3491", None),
        CanonicalKey::Fdc("6/3491".into())
    );
    assert_eq!(
        parse_canonical_key("FDC 6/3491", Some("ZMA")),
        CanonicalKey::Fdc("6/3491".into())
    );
    assert_eq!(
        parse_canonical_key("6/3491", None),
        CanonicalKey::Fdc("6/3491".into())
    );
    assert_eq!(
        parse_canonical_key("tfr-0-6/3491", Some("ZMA")),
        CanonicalKey::Fdc("6/3491".into())
    );

    let icao_a = parse_canonical_key("A5543/26 KBDL", None);
    let icao_b = parse_canonical_key("KBDL A5543/26", None);
    assert_eq!(icao_a, icao_b);
    assert_eq!(
        icao_a,
        CanonicalKey::Icao {
            location: "KBDL".into(),
            number: "A5543/26".into()
        }
    );

    assert_eq!(
        parse_canonical_key("!EWR 12/045", None),
        CanonicalKey::Domestic {
            facility: "EWR".into(),
            number: "12/045".into()
        }
    );
}

#[test]
fn multi_source_tfr_and_briefing_fuse_and_deduplicate_across_2d_3d_and_hits() {
    let mut coord = NotamCoordinator::new();
    coord
        .ingest_graphic_tfr_index(&tfr_index(&["6/3491"]), CAPE_START)
        .unwrap();
    let mut details = BTreeMap::new();
    details.insert("6/3491".to_owned(), CAPE_XML.to_owned());
    coord.ingest_graphic_tfr_details(&details, CAPE_START);
    coord
        .ingest_nms_json(
            FAA_NMS,
            "layers",
            &cape_nms_tfr_envelope("2026-12-19T08:50:00Z", "2026-12-19T08:50:00Z", false),
            Some("W/\"g1\"".into()),
            CAPE_START + 60,
        )
        .unwrap();
    coord.ingest_briefing(cape_briefing_entry("brief-1", true), CAPE_START + 60);

    let overlay = coord.tfr_overlay(CAPE_START + 120);
    assert_eq!(overlay.mapped_ids, vec!["6/3491".to_owned()]);
    let hazards: Value = serde_json::from_str(&coord.hazards_geojson(CAPE_START + 120)).unwrap();
    assert!(hazards["features"].as_array().unwrap().is_empty());

    let notices = coord.world_notices(CAPE_START + 120);
    let epoch = DecimalYear::from_unix_seconds(CAPE_START + 120);
    let ksc = GeodeticPosition::wgs84(28.6, -80.58, 0.0);
    let active_3d = notices.tfrs_near(ksc, 50_000.0, epoch);
    assert_eq!(active_3d.len(), 1);
    assert_eq!(active_3d[0].id.as_str(), "FDC 6/3491");

    let hits = coord.hits_at(CAPE_START + 120, 28.6, -80.58);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].remarks.contains("Cape Canaveral Falcon 9"));
    assert!(
        hits[0]
            .remarks
            .contains("Crossing TFR 09:00-09:15Z along V3")
    );

    let fused = coord.fused_map(CAPE_START + 120);
    let item = &fused["fdc:6/3491"];
    assert!(item.sources.contains(&FAA_GRAPHIC_TFR.to_owned()));
    assert!(item.sources.contains(&FAA_NMS.to_owned()));
}

/// The profile of a flight asks along the route, the sheet of a place asks there.
#[test]
fn a_route_meets_the_restrictions_that_a_tap_there_shows() {
    let mut coord = NotamCoordinator::new();
    coord
        .ingest_graphic_tfr_index(&tfr_index(&["6/3491"]), CAPE_START)
        .unwrap();
    let details = BTreeMap::from([("6/3491".to_owned(), CAPE_XML.to_owned())]);
    coord.ingest_graphic_tfr_details(&details, CAPE_START);
    let nms = cape_nms_tfr_envelope("2026-12-19T08:50:00Z", "2026-12-19T08:50:00Z", false);
    coord
        .ingest_nms_json(FAA_NMS, "layers", &nms, None, CAPE_START + 60)
        .unwrap();

    let now = CAPE_START + 120;
    let positions: Vec<(f64, f64)> = (0..40)
        .map(|step| (28.6, -81.4 + f64::from(step) * 0.05))
        .collect();
    let mut along = coord.route_restrictions(now, &GeoBounds::around(positions.iter().copied()));
    let mut met = 0;
    for &(lat, lon) in &positions {
        let mut tapped = coord.hits_at(now, lat, lon);
        met += tapped.len();
        for hit in &mut tapped {
            hit.outline_geojson = String::new();
        }
        assert_eq!(along.hits_at(now, lat, lon), tapped, "{lat}, {lon}");
    }
    assert!(met > 3 && met < positions.len(), "{met}");
    // Reached before it starts, it is not yet in effect.
    let status = |hits: Vec<InspectedAirspaceHit>| hits.first().map(|h| h.local_type.clone());
    let early = CAPE_START - 3_600;
    assert_eq!(
        status(along.hits_at(early, 28.6, -80.58)),
        status(coord.hits_at(early, 28.6, -80.58))
    );
    assert_ne!(
        status(along.hits_at(early, 28.6, -80.58)),
        status(along.hits_at(now, 28.6, -80.58))
    );

    let elsewhere = GeoBounds::around([(40.6, -74.7), (40.7, -73.8)]);
    let mut away = coord.route_restrictions(now, &elsewhere);
    assert!(away.hits_at(now, 40.6, -74.0).is_empty());
}

#[test]
fn tombstone_blocks_resurrection_from_stale_snapshot_and_marks_briefing_badge() {
    let mut coord = NotamCoordinator::new();
    coord
        .ingest_graphic_tfr_index(&tfr_index(&["6/3491"]), CAPE_START)
        .unwrap();
    let mut details = BTreeMap::new();
    details.insert("6/3491".to_owned(), CAPE_XML.to_owned());
    coord.ingest_graphic_tfr_details(&details, CAPE_START);
    coord.ingest_briefing(cape_briefing_entry("brief-tomb", false), CAPE_START);

    let delta = coord
        .ingest_nms_json(
            FAA_NMS,
            "layers",
            &cape_tombstone_json(),
            None,
            CAPE_START + 120,
        )
        .unwrap();
    assert_eq!(delta.retired, 1);

    assert!(coord.tfr_overlay(CAPE_START + 120).mapped_ids.is_empty());
    let ksc = GeodeticPosition::wgs84(28.6, -80.58, 0.0);
    let epoch = DecimalYear::from_unix_seconds(CAPE_START + 120);
    assert_eq!(
        coord
            .world_notices(CAPE_START + 120)
            .tfrs_near(ksc, 50_000.0, epoch)
            .len(),
        0
    );
    let badges = coord.briefing_status_badges("brief-tomb", CAPE_START + 120);
    assert_eq!(badges.len(), 1);
    assert_eq!(badges[0].status, BriefingItemStatusBadge::CancelledByNms);
    assert!(badges[0].detail.contains("6/3499"));

    let stale_resurrection = coord
        .ingest_nms_json(
            EUROCONTROL_EAD,
            "layers",
            &cape_nms_tfr_envelope("2026-12-19T08:50:00Z", "2026-12-19T08:50:00Z", false),
            None,
            CAPE_START + 180,
        )
        .unwrap();
    assert_eq!(stale_resurrection.ignored_tombstoned, 1);
    assert!(coord.fused_map(CAPE_START + 180).is_empty());
}

#[test]
fn facility_notams_suppresses_dom_icao_twins_and_offline_errors_keep_cache_honest() {
    let mut coord = NotamCoordinator::new();
    let env = json!({
        "as_of_utc": "2026-12-19T08:50:00Z",
        "cursor_utc": "2026-12-19T08:50:00Z",
        "delta": false,
        "stale": false,
        "cache_age_s": 0,
        "source": "faa_nms",
        "sources": ["faa_nms"],
        "coverage": "complete",
        "upstream_status": "ok",
        "items": [
            {
                "nms_id": "NMS_DOM_1",
                "notam_id": "!EWR 12/045",
                "accountability": "EWR",
                "location": "EWR",
                "icao_location": "KEWR",
                "classification": "DOM",
                "keyword": "RWY",
                "severity": "warning",
                "effective_start_utc": "2026-12-19T08:00:00Z",
                "effective_end_utc": "2026-12-19T14:00:00Z",
                "text": "RWY 04L/22R CLSD",
                "raw_text": "!EWR 12/045 EWR RWY 04L/22R CLSD",
                "last_updated_utc": "2026-12-19T08:50:00Z"
            },
            {
                "nms_id": "NMS_INTL_1",
                "notam_id": "KEWR A1205/26",
                "accountability": "KEWR",
                "location": "KEWR",
                "icao_location": "KEWR",
                "classification": "INTL",
                "keyword": "RWY",
                "severity": "warning",
                "effective_start_utc": "2026-12-19T08:00:00Z",
                "effective_end_utc": "2026-12-19T14:00:00Z",
                "text": "RWY   04L/22R   CLSD",
                "raw_text": "A1205/26 NOTAMN ... RWY 04L/22R CLSD",
                "last_updated_utc": "2026-12-19T08:50:00Z"
            }
        ],
        "tombstones": []
    })
    .to_string();

    coord
        .ingest_nms_json(FAA_NMS, "facility:KEWR", &env, None, CAPE_START + 60)
        .unwrap();
    let ewr = coord.facility_notams("KEWR", CAPE_START + 120);
    assert!(!ewr.stale);
    assert_eq!(ewr.items.len(), 1);
    assert!(ewr.items[0].is_closure);

    coord.ingest_nms_error(
        FAA_NMS,
        "facility:KEWR",
        503,
        Some(60),
        "notams_unavailable",
        CAPE_START + 200,
    );
    let stale_ewr = coord.facility_notams("KEWR", CAPE_START + 210);
    assert!(stale_ewr.stale);
    assert_eq!(stale_ewr.upstream_status, "http_503");
    assert_eq!(stale_ewr.items.len(), 1);
}
