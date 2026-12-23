//! Unified projections: 2D TFR/hazards GeoJSON, 3D `world-notices`, tap hits, and airport NOTAMs.

mod spatial;

pub(crate) use spatial::{
    may_describe_hits_in, outline_rings, point_in_ring, project_hits_at, project_world_notices,
};

use crate::key::{
    CanonicalKey, facilities_match, normalize_condition_text, normalize_facility_code,
    parse_canonical_key,
};
use crate::model::{
    BriefingArchiveEntry, ClientTombstone, FacilityNotamEntry, FacilityNotamSummary, FusedNotam,
};
use crate::source::{FAA_NMS, NMS_STALE_S, SourceHealth};
use crate::textgeo;
use crate::wire::{NmsAltitudeDatum, NmsKeyword};
use flightdeck_briefing::{BriefingHazardCategory, BriefingSeverity};
use flightdeck_map::airspace::tfr::{TfrCatalog, TfrOverlay};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn excluded_fdc_ids(tombstones: &BTreeMap<String, ClientTombstone>) -> BTreeSet<String> {
    tombstones
        .keys()
        .filter_map(|wire| match CanonicalKey::from_wire_key(wire) {
            CanonicalKey::Fdc(id) => Some(id),
            _ => None,
        })
        .collect()
}

pub(crate) fn project_tfr_overlay(
    catalog: &TfrCatalog,
    fused: &BTreeMap<String, FusedNotam>,
    tombstones: &BTreeMap<String, ClientTombstone>,
    now_utc_s: i64,
    tfr_stale: bool,
    nms_stale: bool,
) -> TfrOverlay {
    let excluded = excluded_fdc_ids(tombstones);
    let mut overlay = catalog.overlay_excluding(now_utc_s, tfr_stale, &excluded);
    let mapped_fdcs: BTreeSet<String> = overlay.mapped_ids.iter().cloned().collect();

    let mut features = serde_json::from_str::<Value>(&overlay.geojson)
        .ok()
        .and_then(|v| v.get("features")?.as_array().cloned())
        .unwrap_or_default();

    for entry in fused.values() {
        if entry.keyword != NmsKeyword::Tfr
            || !is_effective_at(entry, now_utc_s)
            || textgeo::is_non_active_tfr_qcode(&entry.raw_text, &entry.text)
        {
            continue;
        }
        if let CanonicalKey::Fdc(fdc) = &entry.canonical_key
            && (excluded.contains(fdc) || mapped_fdcs.contains(fdc) || catalog.has_notice(fdc))
        {
            continue;
        }
        let Some(rings) = entry
            .geometry
            .as_ref()
            .map(|g| g.polygon_rings_lon_lat(72))
            .filter(|r| !r.is_empty())
        else {
            continue;
        };
        let status = if nms_stale { "STALE" } else { "ACTIVE" };
        for ring in rings {
            features.push(non_graphic_tfr_feature(entry, ring, status));
        }
        if let Some(short_fdc) = entry.canonical_key.fdc_short_id() {
            overlay.mapped_ids.push(short_fdc.to_owned());
        } else {
            overlay.mapped_ids.push(entry.notam_id.clone());
        }
        if let Some(end) = entry.effective_end_utc_s {
            overlay.next_change = overlay.next_change.into_iter().chain(Some(end)).min();
        }
    }
    overlay.geojson = json!({ "type": "FeatureCollection", "features": features }).to_string();
    overlay
}

fn non_graphic_tfr_feature(entry: &FusedNotam, ring: Vec<[f64; 2]>, status: &str) -> Value {
    json!({
        "type": "Feature",
        "properties": {
            "class": "TFR",
            "tfr_status": status,
            "ident": entry.notam_id,
            "name": entry.location,
            "canonical_key": entry.wire_key,
            "lower_ft": entry.lower_ft.unwrap_or(0),
            "lower_datum": datum_tag(entry.lower_altitude_datum, "sfc"),
            "upper_ft": entry.upper_ft.unwrap_or(18_000),
            "upper_datum": datum_tag(entry.altitude_datum, "msl"),
            "lower_exclusive": false,
            "upper_exclusive": false,
        },
        "geometry": { "type": "Polygon", "coordinates": [ring] }
    })
}

pub(crate) fn project_hazards_geojson(
    fused: &BTreeMap<String, FusedNotam>,
    catalog: &TfrCatalog,
    briefings: &[BriefingArchiveEntry],
    tombstones: &BTreeMap<String, ClientTombstone>,
    now_utc_s: i64,
    nms_stale: bool,
) -> String {
    let mut features = Vec::new();
    let mut covered_keys = BTreeSet::new();

    for entry in fused.values() {
        covered_keys.insert(entry.wire_key.clone());
        if !is_effective_at(entry, now_utc_s) || entry.keyword == NmsKeyword::Tfr {
            continue;
        }
        if let Some(feat) = fused_hazard_feature(entry, nms_stale) {
            features.push(feat);
        }
    }

    if let Some(latest) = briefings.last() {
        let excluded_fdc = excluded_fdc_ids(tombstones);
        for item in &latest.items {
            if matches!(
                item.category,
                BriefingHazardCategory::WeatherAdvisory
                    | BriefingHazardCategory::Metar
                    | BriefingHazardCategory::Taf
                    | BriefingHazardCategory::Pirep
            ) {
                continue;
            }
            let ckey = parse_canonical_key(&item.id, Some(&item.code));
            let wire = ckey.as_wire_key();
            if tombstones.contains_key(&wire) || covered_keys.contains(&wire) {
                continue;
            }
            if let Some(fdc) = ckey.fdc_short_id()
                && (excluded_fdc.contains(fdc) || catalog.has_notice(fdc))
            {
                continue;
            }
            if let Some(end) = item.effective.as_ref().and_then(|e| e.end)
                && (end as i64) < now_utc_s
            {
                continue;
            }
            if let Some(feat) = briefing_fallback_feature(item, &wire) {
                features.push(feat);
            }
        }
    }

    json!({ "type": "FeatureCollection", "features": features }).to_string()
}

pub(crate) fn project_facility_notams(
    code: &str,
    fused: &BTreeMap<String, FusedNotam>,
    health: &BTreeMap<String, SourceHealth>,
    now_utc_s: i64,
) -> FacilityNotamSummary {
    let target = code.trim().to_ascii_uppercase();
    let nms_health = health.get(FAA_NMS);
    let stale = nms_health.is_none_or(|h| h.is_stale(now_utc_s, NMS_STALE_S));
    let as_of_utc_s = nms_health.and_then(|h| h.last_sync_utc_s);
    let upstream_status = nms_health
        .map(|h| h.upstream_status.clone())
        .unwrap_or_else(|| "pending".to_owned());

    let mut matched: Vec<&FusedNotam> = fused
        .values()
        .filter(|entry| is_effective_at(entry, now_utc_s))
        .filter(|entry| {
            facilities_match(&entry.location, &target)
                || entry
                    .icao_location
                    .as_deref()
                    .is_some_and(|icao| facilities_match(icao, &target))
        })
        .collect();

    matched.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.effective_start_utc_s.cmp(&b.effective_start_utc_s))
            .then_with(|| a.wire_key.cmp(&b.wire_key))
    });

    let mut seen_twins = BTreeSet::new();
    let mut items = Vec::new();
    for entry in matched {
        let twin_sig = (
            normalize_facility_code(&entry.location),
            normalize_condition_text(&entry.text),
        );
        if !twin_sig.1.is_empty() && !seen_twins.insert(twin_sig) {
            continue;
        }
        let is_closure = matches!(
            entry.keyword,
            NmsKeyword::Rwy | NmsKeyword::Twy | NmsKeyword::Ad
        ) && (entry.text.contains("CLSD") || entry.text.contains("CLOSED"));
        items.push(FacilityNotamEntry {
            canonical_key: entry.wire_key.clone(),
            notam_id: entry.notam_id.clone(),
            keyword: entry.keyword,
            severity: entry.severity,
            effective_start_utc_s: entry.effective_start_utc_s,
            effective_end_utc_s: entry.effective_end_utc_s,
            is_closure,
            text: entry.text.clone(),
            raw_text: entry.raw_text.clone(),
            plain_text: entry.plain_text.clone(),
            sources: entry.sources.clone(),
        });
    }

    FacilityNotamSummary {
        facility: target,
        stale,
        as_of_utc_s,
        upstream_status,
        items,
    }
}

pub(crate) fn is_effective_at(entry: &FusedNotam, now_utc_s: i64) -> bool {
    entry.effective_start_utc_s <= now_utc_s
        && entry.effective_end_utc_s.is_none_or(|end| end > now_utc_s)
}

pub(crate) fn datum_tag(datum: Option<NmsAltitudeDatum>, default: &'static str) -> &'static str {
    match datum {
        Some(NmsAltitudeDatum::Sfc) => "sfc",
        Some(NmsAltitudeDatum::Agl) => "agl",
        Some(NmsAltitudeDatum::Msl) => "msl",
        Some(NmsAltitudeDatum::Fl) => "fl",
        Some(NmsAltitudeDatum::Unl) => "unl",
        _ => default,
    }
}

fn fused_hazard_feature(entry: &FusedNotam, stale: bool) -> Option<Value> {
    let geom = entry.geometry.as_ref()?;
    let geom_json = serde_json::to_value(geom).ok()?;
    let feature_kind = match entry.keyword {
        NmsKeyword::Sua => "sua",
        NmsKeyword::Rwy => "runway_closure",
        _ => "notam_hazard",
    };
    Some(json!({
        "type": "Feature",
        "properties": {
            "feature_kind": feature_kind,
            "canonical_key": entry.wire_key,
            "notam_id": entry.notam_id,
            "location": entry.location,
            "severity": entry.severity,
            "keyword": entry.keyword,
            "stale": stale,
            "text": entry.text,
            "affected_airspace_key": entry.affected_airspace_key,
        },
        "geometry": geom_json,
    }))
}

fn briefing_fallback_feature(
    item: &flightdeck_briefing::BriefingAttentionItem,
    wire_key: &str,
) -> Option<Value> {
    let geom_val = match (&item.geometry, item.latitude_deg, item.longitude_deg) {
        (Some(g), _, _) => {
            if let Some(ring) = g.closed_polygon_ring_lon_lat(72) {
                json!({ "type": "Polygon", "coordinates": [ring] })
            } else {
                let lat = item.latitude_deg?;
                let lon = item.longitude_deg?;
                json!({ "type": "Point", "coordinates": [lon, lat] })
            }
        }
        (None, Some(lat), Some(lon)) => json!({ "type": "Point", "coordinates": [lon, lat] }),
        _ => return None,
    };
    let sev = match item.severity {
        BriefingSeverity::Warning => "warning",
        BriefingSeverity::Caution => "caution",
        BriefingSeverity::Advisory => "advisory",
        BriefingSeverity::Info => "info",
    };
    Some(json!({
        "type": "Feature",
        "properties": {
            "feature_kind": "briefing_notam",
            "canonical_key": wire_key,
            "notam_id": item.id,
            "location": item.code,
            "severity": sev,
            "stale": false,
            "text": item.title,
        },
        "geometry": geom_val,
    }))
}
