//! Runway-closure and diamond point GeoJSON feature builders.

use crate::models::{
    BriefingAttentionItem, BriefingHazardCategory, BriefingRunwayClosureLine, BriefingSeverity,
};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub fn append_runway_closure_features(
    visible: &[&BriefingAttentionItem],
    closures: &[BriefingRunwayClosureLine],
    selected_ids: &HashSet<String>,
    sub_selected_id: Option<&str>,
    out: &mut Vec<Value>,
) {
    let mut severity_by_id: HashMap<&str, BriefingSeverity> = HashMap::new();
    for &item in visible {
        severity_by_id
            .entry(item.id.as_str())
            .or_insert(item.severity);
    }
    for closure in closures {
        let Some(&severity) = severity_by_id.get(closure.item_id.as_str()) else {
            continue;
        };
        let mut props = Map::new();
        props.insert("item_id".to_owned(), Value::String(closure.item_id.clone()));
        props.insert("kind".to_owned(), Value::String("runway_closed".to_owned()));
        props.insert(
            "severity".to_owned(),
            Value::String(severity.as_str().to_owned()),
        );
        props.insert("scheduled".to_owned(), Value::Bool(closure.scheduled));
        mark_selected(&mut props, &closure.item_id, selected_ids, sub_selected_id);
        out.push(json!({
            "type": "Feature",
            "geometry": {
                "type": "LineString",
                "coordinates": [[closure.lon_a, closure.lat_a], [closure.lon_b, closure.lat_b]]
            },
            "properties": Value::Object(props),
        }));
        if closure.mark_ends {
            let mid_lon = 0.5 * (closure.lon_a + closure.lon_b);
            let mid_lat = 0.5 * (closure.lat_a + closure.lat_b);
            for (lon, lat) in [
                (closure.lon_a, closure.lat_a),
                (mid_lon, mid_lat),
                (closure.lon_b, closure.lat_b),
            ] {
                let mut end_props = Map::new();
                end_props.insert("item_id".to_owned(), Value::String(closure.item_id.clone()));
                end_props.insert(
                    "kind".to_owned(),
                    Value::String("runway_closed_end".to_owned()),
                );
                end_props.insert("badge_id".to_owned(), Value::String("rwyx".to_owned()));
                mark_selected(
                    &mut end_props,
                    &closure.item_id,
                    selected_ids,
                    sub_selected_id,
                );
                out.push(point_feature(lon, lat, end_props));
            }
        } else if !closure.scheduled {
            let mut end_props = Map::new();
            end_props.insert("item_id".to_owned(), Value::String(closure.item_id.clone()));
            end_props.insert(
                "kind".to_owned(),
                Value::String("runway_closed_partial_x".to_owned()),
            );
            end_props.insert("badge_id".to_owned(), Value::String("rwyx".to_owned()));
            mark_selected(
                &mut end_props,
                &closure.item_id,
                selected_ids,
                sub_selected_id,
            );
            out.push(point_feature(closure.lon_a, closure.lat_a, end_props));
        }
    }
}

pub fn append_diamond_features(
    visible: &[&BriefingAttentionItem],
    selected_ids: &HashSet<String>,
    sub_selected_id: Option<&str>,
    anchored: Option<&HashMap<String, (f64, f64)>>,
    out: &mut Vec<Value>,
) {
    for &item in visible {
        if item
            .geometry
            .as_ref()
            .and_then(|g| g.closed_polygon_ring_lon_lat(36))
            .is_some()
        {
            continue;
        }
        let include = match item.category {
            BriefingHazardCategory::Notam
            | BriefingHazardCategory::ClosedUnsafeNotam
            | BriefingHazardCategory::Unclassified => is_single_point(item),
            BriefingHazardCategory::Pirep
            | BriefingHazardCategory::WeatherAdvisory
            | BriefingHazardCategory::Tfr => true,
            BriefingHazardCategory::Metar | BriefingHazardCategory::Taf => false,
        };
        if !include {
            continue;
        }
        let Some((lat, lon)) = item_lat_lon(item, anchored) else {
            continue;
        };
        let sev_str = item.severity.as_str();
        let mut props = Map::new();
        props.insert("item_id".to_owned(), Value::String(item.id.clone()));
        props.insert(
            "kind".to_owned(),
            Value::String("hazard_diamond".to_owned()),
        );
        props.insert(
            "hazard_group".to_owned(),
            Value::String(group_name(item.category).to_owned()),
        );
        props.insert("severity".to_owned(), Value::String(sev_str.to_owned()));
        props.insert(
            "badge_id".to_owned(),
            Value::String(format!("diamond|{sev_str}")),
        );
        props.insert("sort".to_owned(), json!(sort_rank(item.severity)));
        props.insert("label".to_owned(), Value::String(item.code.clone()));
        mark_selected(&mut props, &item.id, selected_ids, sub_selected_id);
        out.push(point_feature(lon, lat, props));
    }
}

pub fn mark_selected(
    props: &mut Map<String, Value>,
    item_id: &str,
    selected_ids: &HashSet<String>,
    sub_selected_id: Option<&str>,
) {
    if selected_ids.contains(item_id) {
        props.insert("selected".to_owned(), Value::Bool(true));
        props.insert("is_selected".to_owned(), Value::Bool(true));
    }
    if sub_selected_id == Some(item_id) {
        props.insert("sub_selected".to_owned(), Value::Bool(true));
    }
}

pub fn item_lat_lon(
    item: &BriefingAttentionItem,
    anchored: Option<&HashMap<String, (f64, f64)>>,
) -> Option<(f64, f64)> {
    if let (Some(lat), Some(lon)) = (item.latitude_deg, item.longitude_deg) {
        return Some((lat, lon));
    }
    anchored.and_then(|map| map.get(&item.id).copied())
}

pub fn is_single_point(item: &BriefingAttentionItem) -> bool {
    matches!(item.notam_keyword.as_deref(), Some("OBST" | "NAV"))
}

pub fn sort_rank(severity: BriefingSeverity) -> i32 {
    match severity {
        BriefingSeverity::Warning => 3,
        BriefingSeverity::Caution => 2,
        BriefingSeverity::Advisory => 1,
        BriefingSeverity::Info => 0,
    }
}

pub fn group_name(category: BriefingHazardCategory) -> &'static str {
    match category {
        BriefingHazardCategory::Tfr => "tfr",
        BriefingHazardCategory::ClosedUnsafeNotam => "closed_notam",
        BriefingHazardCategory::Unclassified => "unclassified",
        BriefingHazardCategory::Notam => "notam",
        BriefingHazardCategory::WeatherAdvisory => "wx",
        BriefingHazardCategory::Metar => "metar",
        BriefingHazardCategory::Taf => "taf",
        BriefingHazardCategory::Pirep => "pirep",
    }
}

pub fn point_feature(lon: f64, lat: f64, props: Map<String, Value>) -> Value {
    json!({
        "type": "Feature",
        "geometry": { "type": "Point", "coordinates": [lon, lat] },
        "properties": Value::Object(props),
    })
}
