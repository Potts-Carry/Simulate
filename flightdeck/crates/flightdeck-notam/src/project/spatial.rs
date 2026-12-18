//! 3D `world-notices` projection and tap-to-inspect hit assembly.

use super::{datum_tag, excluded_fdc_ids, is_effective_at};
use crate::key::CanonicalKey;
use crate::model::{ClientTombstone, FusedNotam};
use crate::wire::NmsKeyword;
use flightbag_core::{AltitudeDatum, VerticalLimit};
use flightdeck_map::airspace::nms_mirror::{NmsWorldNotice, parse_world_notice_value};
use flightdeck_map::airspace::query::InspectedAirspaceHit;
use flightdeck_map::airspace::tfr::{TfrAreaSnapshot, TfrCatalog};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use world_core::{DecimalYear, GeodeticPosition, ValidityWindow};
use world_notices::{
    LateralShape, NoticeAltitude, NoticeId, NoticesStore, TfrKind, TfrNotice, VerticalBand,
};

const FEET_TO_METRES: f64 = 0.3048;

pub(crate) fn project_world_notices(
    catalog: &TfrCatalog,
    fused: &BTreeMap<String, FusedNotam>,
    tombstones: &BTreeMap<String, ClientTombstone>,
    now_utc_s: i64,
) -> NoticesStore {
    let mut store = NoticesStore::default();
    let excluded = excluded_fdc_ids(tombstones);
    let mut added_tfrs = BTreeSet::new();

    for area in catalog.active_or_upcoming_areas(now_utc_s) {
        if !area.active_now || excluded.contains(&area.fdc_id) {
            continue;
        }
        let wire = CanonicalKey::Fdc(area.fdc_id.clone()).as_wire_key();
        if let Some(notice) = tfr_snapshot_to_world_notice(&area, now_utc_s)
            && store.upsert_tfr(notice).is_ok()
        {
            added_tfrs.insert(wire);
        }
    }

    for entry in fused.values() {
        if !is_effective_at(entry, now_utc_s) {
            continue;
        }
        let Some(raw_notice) = &entry.world_notice else {
            continue;
        };
        let Ok(parsed) = parse_world_notice_value(raw_notice) else {
            continue;
        };
        match parsed {
            NmsWorldNotice::Tfr(tfr) => {
                if !added_tfrs.contains(&entry.wire_key) && store.upsert_tfr(tfr).is_ok() {
                    added_tfrs.insert(entry.wire_key.clone());
                }
            }
            NmsWorldNotice::SuaActivation(sua) => {
                store.upsert_sua_activation(sua).ok();
            }
            NmsWorldNotice::SurfaceClosure(closure) => {
                store.upsert_surface_closure(closure).ok();
            }
        }
    }
    store
}

pub(crate) fn project_hits_at(
    catalog: &TfrCatalog,
    fused: &BTreeMap<String, FusedNotam>,
    tombstones: &BTreeMap<String, ClientTombstone>,
    now_utc_s: i64,
    stale: (bool, bool),
    coord: (f64, f64),
) -> Vec<InspectedAirspaceHit> {
    let (tfr_stale, nms_stale) = stale;
    let (lat, lon) = coord;
    let excluded = excluded_fdc_ids(tombstones);
    let mut hits = catalog.hits_at_excluding(now_utc_s, tfr_stale, lat, lon, &excluded);
    let mut seen_fdcs = BTreeSet::new();

    for hit in &mut hits {
        let hit_fdcs: Vec<String> = hit
            .ident
            .trim_start_matches("FDC ")
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        for fdc in hit_fdcs {
            seen_fdcs.insert(fdc.clone());
            let wire = CanonicalKey::Fdc(fdc).as_wire_key();
            if let Some(entry) = fused.get(&wire) {
                enrich_hit_remarks(hit, entry);
            }
        }
    }

    for entry in fused.values() {
        if entry.keyword != NmsKeyword::Tfr || !is_effective_at(entry, now_utc_s) {
            continue;
        }
        if let Some(fdc) = entry.canonical_key.fdc_short_id()
            && (excluded.contains(fdc) || seen_fdcs.contains(fdc))
        {
            continue;
        }
        if let Some(hit) = fused_tfr_hit_at(entry, nms_stale, lat, lon) {
            hits.push(hit);
        }
    }

    hits
}

fn tfr_snapshot_to_world_notice(area: &TfrAreaSnapshot, now_utc_s: i64) -> Option<TfrNotice> {
    let id_str = format!("FDC {}", area.fdc_id);
    let id = NoticeId::parse(id_str.trim_start_matches('!')).ok()?;
    let mut vertices: Vec<GeodeticPosition> = area
        .ring_lon_lat
        .iter()
        .map(|&[lon, lat]| GeodeticPosition::wgs84(lat, lon, 0.0))
        .collect();
    if vertices.len() > 3 && vertices.first() == vertices.last() {
        vertices.pop();
    }
    let lateral = LateralShape::Polygon { vertices };
    lateral.validate().ok()?;

    let from_s = area.window_start.unwrap_or(now_utc_s);
    let until_s = area
        .window_end
        .unwrap_or_else(|| from_s.saturating_add(7 * 86_400))
        .max(from_s.saturating_add(1));

    Some(TfrNotice {
        id,
        kind: classify_tfr_kind(&area.category),
        lateral,
        vertical: VerticalBand {
            floor: limit_to_notice_altitude(area.lower, false),
            ceiling: limit_to_notice_altitude(area.upper, true),
        },
        valid: ValidityWindow {
            from: DecimalYear::from_unix_seconds(from_s),
            until: DecimalYear::from_unix_seconds(until_s),
        },
        cancelled: false,
        provenance: None,
    })
}

fn classify_tfr_kind(category: &str) -> TfrKind {
    let up = category.to_ascii_uppercase();
    if up.contains("VIP") {
        TfrKind::Vip
    } else if up.contains("SPACE") {
        TfrKind::SpaceOperations
    } else if up.contains("SECURITY") || up.contains("DEFENSE") {
        TfrKind::SecurityDefense
    } else if up.contains("STADIUM") || up.contains("SPORT") {
        TfrKind::StadiumSporting
    } else if up.contains("AIRSHOW") || up.contains("DEMO") {
        TfrKind::AerialDemonstration
    } else if up.contains("HAZARD") || up.contains("DISASTER") {
        TfrKind::HazardDisaster
    } else {
        TfrKind::Special
    }
}

fn limit_to_notice_altitude(limit: VerticalLimit, is_upper: bool) -> NoticeAltitude {
    match limit.datum {
        AltitudeDatum::Surface => {
            if is_upper {
                NoticeAltitude::GeometricMsl(300.0)
            } else {
                NoticeAltitude::Surface
            }
        }
        AltitudeDatum::FlightLevel => {
            let fl = u16::try_from((limit.value_ft / 100).clamp(1, 999)).unwrap_or(180);
            NoticeAltitude::FlightLevel(fl)
        }
        AltitudeDatum::Unlimited => NoticeAltitude::GeometricMsl(30_480.0),
        AltitudeDatum::Msl | AltitudeDatum::Agl => {
            NoticeAltitude::GeometricMsl(f64::from(limit.value_ft) * FEET_TO_METRES)
        }
    }
}

fn enrich_hit_remarks(hit: &mut InspectedAirspaceHit, entry: &FusedNotam) {
    let text = if !entry.plain_text.is_empty() {
        entry.plain_text.as_str()
    } else if !entry.raw_text.is_empty() {
        entry.raw_text.as_str()
    } else {
        entry.text.as_str()
    };
    if !text.is_empty() && !hit.remarks.contains(text) {
        if !hit.remarks.is_empty() {
            hit.remarks.push_str("\n\n");
        }
        hit.remarks.push_str(text);
    }
    if let Some(passing) = &entry.briefing_passing
        && let Some(summary) = &passing.summary
        && !hit.remarks.contains(summary)
    {
        hit.remarks.push_str("\n\nRoute Crossing: ");
        hit.remarks.push_str(summary);
    }
}

fn fused_tfr_hit_at(
    entry: &FusedNotam,
    stale: bool,
    lat: f64,
    lon: f64,
) -> Option<InspectedAirspaceHit> {
    let geom = entry.geometry.as_ref()?;
    let rings = geom.polygon_rings_lon_lat(36);
    if !rings.iter().any(|r| point_in_ring(r, lat, lon)) {
        return None;
    }
    let (clat, clon) = geom.representative_lat_lon().unwrap_or((lat, lon));
    let lower_ft = entry.lower_ft.unwrap_or(0);
    let upper_ft = entry.upper_ft.unwrap_or(18_000);
    let outline_ring = rings.first()?;
    let outline = json!({
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "properties": { "class": "TFR", "ident": entry.notam_id },
            "geometry": { "type": "Polygon", "coordinates": [outline_ring] }
        }]
    })
    .to_string();
    Some(InspectedAirspaceHit {
        airspace_key: format!("TFR:{}", entry.wire_key),
        ident: entry.notam_id.clone(),
        name: format!("{} · TFR", entry.location),
        class_code: "TFR".to_owned(),
        local_type: if stale { "STALE" } else { "ACTIVE" }.to_owned(),
        lower_ft,
        upper_ft,
        lower_datum: datum_tag(entry.lower_altitude_datum, "sfc").to_owned(),
        upper_datum: datum_tag(entry.altitude_datum, "msl").to_owned(),
        lower_exclusive: false,
        upper_exclusive: false,
        lower_min_agl_ft: None,
        upper_min_agl_ft: None,
        altitude_summary: format!("{lower_ft}' - {upper_ft}'"),
        agency: entry.accountability.clone(),
        hours: entry.schedule_text.clone(),
        is_enroute_blanket: false,
        center_lat: clat,
        center_lon: clon,
        frequencies: Vec::new(),
        remarks: entry.raw_text.clone(),
        cruise_table: None,
        outline_geojson: outline,
    })
}

fn point_in_ring(ring: &[[f64; 2]], lat: f64, lon: f64) -> bool {
    let mut inside = false;
    for pair in ring.windows(2) {
        let (Some(&[x1, y1]), Some(&[x2, y2])) = (pair.first(), pair.get(1)) else {
            continue;
        };
        let crosses = (y1 > lat) != (y2 > lat);
        if crosses && lon < x1 + (lat - y1) * (x2 - x1) / (y2 - y1) {
            inside = !inside;
        }
    }
    inside
}
