//! Map features for route changes that the pilot has not accepted yet.

use serde_json::{Value, json};

use super::stable_feature_id;
use crate::cross_bearing::CrossBearingLeg;
use crate::flight_plan::models::FlightPlanWaypoint;

/// Draws the inbound leg along its great circle, and the point where it starts.
pub(super) fn append_crossing_preview(features: &mut Vec<Value>, leg: &CrossBearingLeg) {
    let line: Vec<[f64; 2]> = leg.samples.iter().map(|[lat, lon]| [*lon, *lat]).collect();
    features.push(json!({
        "type": "Feature",
        "id": stable_feature_id(&format!("crossing_leg:{}", leg.ident)),
        "properties": { "kind": "preview_leg" },
        "geometry": { "type": "LineString", "coordinates": line },
    }));
    features.push(json!({
        "type": "Feature",
        "id": stable_feature_id(&format!("crossing_start:{}", leg.ident)),
        "properties": { "kind": "preview_waypoint", "ident": leg.ident, "label": leg.ident },
        "geometry": { "type": "Point", "coordinates": [leg.longitude_deg, leg.latitude_deg] },
    }));
}

/// Draws the legs and points of a procedure being looked at.
pub(super) fn append_preview_features(
    features: &mut Vec<Value>,
    primary: &[FlightPlanWaypoint],
    missed: &[FlightPlanWaypoint],
    points: &[FlightPlanWaypoint],
) {
    for idx in 1..primary.len() {
        let Some(a) = primary.get(idx - 1) else {
            continue;
        };
        let Some(b) = primary.get(idx) else { continue };
        let key = format!("preview_leg:{idx}:{}:{}", a.ident, b.ident);
        features.push(json!({
            "type": "Feature",
            "id": stable_feature_id(&key),
            "properties": { "kind": "preview_leg" },
            "geometry": {
                "type": "LineString",
                "coordinates": [[a.longitude_deg, a.latitude_deg], [b.longitude_deg, b.latitude_deg]],
            },
        }));
    }
    if !missed.is_empty() {
        let mut chain: Vec<&FlightPlanWaypoint> = Vec::with_capacity(missed.len().wrapping_add(1));
        if let Some(last_p) = primary.last() {
            chain.push(last_p);
        }
        chain.extend(missed.iter());
        for idx in 1..chain.len() {
            let Some(a) = chain.get(idx - 1) else {
                continue;
            };
            let Some(b) = chain.get(idx) else { continue };
            let key = format!("preview_missed:{idx}:{}:{}", a.ident, b.ident);
            features.push(json!({
                "type": "Feature",
                "id": stable_feature_id(&key),
                "properties": { "kind": "preview_missed_leg" },
                "geometry": {
                    "type": "LineString",
                    "coordinates": [[a.longitude_deg, a.latitude_deg], [b.longitude_deg, b.latitude_deg]],
                },
            }));
        }
    }
    for (idx, wp) in points.iter().enumerate() {
        let key = format!("preview_wp:{idx}:{}", wp.ident);
        features.push(json!({
            "type": "Feature",
            "id": stable_feature_id(&key),
            "properties": {
                "kind": "preview_waypoint",
                "ident": wp.ident,
                "label": wp.ident,
                "is_missed": wp.is_missed_approach,
            },
            "geometry": {
                "type": "Point",
                "coordinates": [wp.longitude_deg, wp.latitude_deg],
            },
        }));
    }
}
