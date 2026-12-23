//! Map labels for the times on target of a route.

use serde_json::{Value, json};

use super::stable_feature_id;
use crate::flight_plan::models::FlightPlanWaypoint;
use crate::tot::format_clock;

/// Labels every timed point with its time, always in Zulu so that the map reads the same for
/// everyone on the frequency.
pub(super) fn append_time_labels(features: &mut Vec<Value>, waypoints: &[FlightPlanWaypoint]) {
    for (idx, wp) in waypoints.iter().enumerate() {
        let Some(tot_utc_s) = wp.tot_utc_s else {
            continue;
        };
        features.push(json!({
            "type": "Feature",
            "id": stable_feature_id(&format!("tot:{idx}:{}:{tot_utc_s}", wp.ident)),
            "properties": {
                "kind": "waypoint_time",
                "ident": wp.ident,
                "label": format!("TOT {}", format_clock(tot_utc_s, 0)),
            },
            "geometry": {
                "type": "Point",
                "coordinates": [wp.longitude_deg, wp.latitude_deg],
            },
        }));
    }
}
