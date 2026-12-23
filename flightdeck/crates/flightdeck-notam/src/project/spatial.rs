//! 3D `world-notices` projection and tap-to-inspect hit assembly.

use super::{datum_tag, excluded_fdc_ids, is_effective_at};
use crate::key::CanonicalKey;
use crate::model::{ClientTombstone, FusedNotam};
use crate::textgeo;
use crate::wire::{NmsAltitudeDatum, NmsGeometry, NmsKeyword};
use flightbag_core::{AltitudeDatum, VerticalLimit};
use flightdeck_map::airspace::nms_mirror::{NmsWorldNotice, parse_world_notice_value};
use flightdeck_map::airspace::query::{GeoBounds, InspectedAirspaceHit, limits_in_words};
use flightdeck_map::airspace::tfr::{TfrAreaSnapshot, TfrCatalog};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use world_core::{DecimalYear, GeodeticPosition, ValidityWindow};
use world_notices::{
    LateralShape, NoticeAltitude, NoticeId, NoticesStore, TfrKind, TfrNotice, VerticalBand,
};

const FEET_TO_METRES: f64 = 0.3048;
/// Corners a circular restriction is drawn with.
const RING_CORNERS: usize = 72;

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
        if let Some(raw_notice) = &entry.world_notice
            && let Ok(parsed) = parse_world_notice_value(raw_notice)
        {
            match parsed {
                NmsWorldNotice::Tfr(tfr) => {
                    if !added_tfrs.contains(&entry.wire_key)
                        && !textgeo::is_non_active_tfr_qcode(&entry.raw_text, &entry.text)
                        && store.upsert_tfr(tfr).is_ok()
                    {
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
            continue;
        }
        if entry.keyword == NmsKeyword::Tfr
            && !added_tfrs.contains(&entry.wire_key)
            && !textgeo::is_non_active_tfr_qcode(&entry.raw_text, &entry.text)
        {
            let mut any_added = false;
            for notice in synthesize_tfr_world_notices(entry) {
                if store.upsert_tfr(notice).is_ok() {
                    any_added = true;
                }
            }
            if any_added {
                added_tfrs.insert(entry.wire_key.clone());
            }
        }
    }
    store
}

/// False for a notice that says nothing about positions in `bounds`: neither its own area nor the
/// graphic it is published with, which is one of those in `catalog`, reaches into them.
pub(crate) fn may_describe_hits_in(
    entry: &FusedNotam,
    catalog: &TfrCatalog,
    bounds: &GeoBounds,
) -> bool {
    entry
        .canonical_key
        .fdc_short_id()
        .is_some_and(|fdc| catalog.lists(fdc))
        || outline_rings(entry).iter().any(|ring| {
            bounds.meets(&GeoBounds::around(
                ring.iter().map(|&[lon, lat]| (lat, lon)),
            ))
        })
}

/// Outer rings of the area a notice gives itself, in longitude and latitude.
pub(crate) fn outline_rings(entry: &FusedNotam) -> Vec<Vec<[f64; 2]>> {
    entry
        .geometry
        .as_ref()
        .map(|geometry| geometry.polygon_rings_lon_lat(RING_CORNERS))
        .unwrap_or_default()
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
        if entry.keyword != NmsKeyword::Tfr
            || !is_effective_at(entry, now_utc_s)
            || textgeo::is_non_active_tfr_qcode(&entry.raw_text, &entry.text)
        {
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

fn vertical_limit(
    value_ft: i32,
    datum: Option<NmsAltitudeDatum>,
    unstated: AltitudeDatum,
) -> VerticalLimit {
    let datum = match datum {
        Some(NmsAltitudeDatum::Sfc) => AltitudeDatum::Surface,
        Some(NmsAltitudeDatum::Agl) => AltitudeDatum::Agl,
        Some(NmsAltitudeDatum::Msl) => AltitudeDatum::Msl,
        Some(NmsAltitudeDatum::Fl) => AltitudeDatum::FlightLevel,
        Some(NmsAltitudeDatum::Unl) => AltitudeDatum::Unlimited,
        _ => unstated,
    };
    VerticalLimit {
        value_ft,
        datum,
        exclusive: false,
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
    let rings = geom.polygon_rings_lon_lat(RING_CORNERS);
    if !rings.iter().any(|r| point_in_ring(r, lat, lon)) {
        return None;
    }
    let (clat, clon) = geom.representative_lat_lon().unwrap_or((lat, lon));
    let lower_ft = entry.lower_ft.unwrap_or(0);
    let upper_ft = entry.upper_ft.unwrap_or(18_000);
    let geometry_json = if rings.len() > 1 {
        let polys: Vec<[Vec<[f64; 2]>; 1]> = rings.into_iter().map(|r| [r]).collect();
        json!({ "type": "MultiPolygon", "coordinates": polys })
    } else {
        let outline_ring = rings.into_iter().next()?;
        json!({ "type": "Polygon", "coordinates": [outline_ring] })
    };
    let outline = json!({
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "properties": { "class": "TFR", "ident": entry.notam_id },
            "geometry": geometry_json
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
        altitude_summary: limits_in_words(
            vertical_limit(lower_ft, entry.lower_altitude_datum, AltitudeDatum::Surface),
            vertical_limit(upper_ft, entry.altitude_datum, AltitudeDatum::Msl),
        ),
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

pub(crate) fn point_in_ring(ring: &[[f64; 2]], lat: f64, lon: f64) -> bool {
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

fn synthesize_tfr_world_notices(entry: &FusedNotam) -> Vec<TfrNotice> {
    let Some(geom) = &entry.geometry else {
        return Vec::new();
    };
    let from_s = entry.effective_start_utc_s;
    let until_s = entry
        .effective_end_utc_s
        .unwrap_or_else(|| from_s.saturating_add(7 * 86_400))
        .max(from_s.saturating_add(1));
    let valid = ValidityWindow {
        from: DecimalYear::from_unix_seconds(from_s),
        until: DecimalYear::from_unix_seconds(until_s),
    };
    let vertical = VerticalBand {
        floor: entry_altitude_to_notice(entry.lower_ft, entry.lower_altitude_datum, false),
        ceiling: entry_altitude_to_notice(entry.upper_ft, entry.altitude_datum, true),
    };
    let kind = classify_tfr_kind(&entry.text);
    let shapes: Vec<LateralShape> = match geom {
        NmsGeometry::Point { .. } => Vec::new(),
        NmsGeometry::Circle {
            coordinates: [lon, lat],
            circle_m,
        } => vec![LateralShape::Circle {
            center: GeodeticPosition::wgs84(*lat, *lon, 0.0),
            radius_m: *circle_m,
        }],
        NmsGeometry::Polygon { .. } | NmsGeometry::MultiPolygon { .. } => geom
            .polygon_rings_lon_lat(RING_CORNERS)
            .into_iter()
            .filter_map(|ring| {
                let mut vertices: Vec<GeodeticPosition> = ring
                    .iter()
                    .map(|&[lon, lat]| GeodeticPosition::wgs84(lat, lon, 0.0))
                    .collect();
                if vertices.len() > 3 && vertices.first() == vertices.last() {
                    vertices.pop();
                }
                let shape = LateralShape::Polygon { vertices };
                shape.validate().ok().map(|()| shape)
            })
            .collect(),
    };
    let count = shapes.len();
    shapes
        .into_iter()
        .enumerate()
        .filter_map(|(idx, lateral)| {
            let suffix = (count > 1).then(|| format!("-{}", idx.saturating_add(1)));
            let id = make_notice_id(&entry.notam_id, suffix.as_deref())?;
            Some(TfrNotice {
                id,
                kind,
                lateral,
                vertical,
                valid,
                cancelled: false,
                provenance: None,
            })
        })
        .collect()
}

fn entry_altitude_to_notice(
    ft: Option<i32>,
    datum: Option<NmsAltitudeDatum>,
    is_upper: bool,
) -> NoticeAltitude {
    match datum {
        Some(NmsAltitudeDatum::Sfc) => {
            if is_upper {
                NoticeAltitude::GeometricMsl(300.0)
            } else {
                NoticeAltitude::Surface
            }
        }
        Some(NmsAltitudeDatum::Unl) => NoticeAltitude::FlightLevel(999),
        Some(NmsAltitudeDatum::Fl) => {
            let fl = u16::try_from((ft.unwrap_or(18_000) / 100).clamp(1, 999)).unwrap_or(180);
            NoticeAltitude::FlightLevel(fl)
        }
        _ => {
            let val = ft.unwrap_or(if is_upper { 18_000 } else { 0 });
            if !is_upper && val <= 0 {
                NoticeAltitude::Surface
            } else {
                NoticeAltitude::GeometricMsl(f64::from(val.max(0)) * FEET_TO_METRES)
            }
        }
    }
}

fn make_notice_id(raw_id: &str, suffix: Option<&str>) -> Option<NoticeId> {
    let clean: String = raw_id
        .trim()
        .trim_start_matches('!')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | ' '))
        .collect();
    let suf = suffix.unwrap_or("");
    let max_prefix = 16_usize.checked_sub(suf.len())?;
    let truncated: String = clean.chars().take(max_prefix).collect();
    let candidate = format!("{truncated}{suf}");
    NoticeId::parse(&candidate).ok()
}
