//! Carries across a save what ICAO route text cannot say about a waypoint: its altitude, its turn,
//! its time on target, and the exact place and name of a coordinate point.

use std::collections::HashMap;

use flightdeck_map::flight_plan::{
    FlightPlanWaypoint, WaypointAltitudeConstraint, WaypointKind, WaypointTurnDirection,
    WaypointTurnType, icao_point_text, parse_altitude_constraint,
};
use icao_fpl::{ExactPosition, WaypointNavOverride};

const E7: f64 = 1e7;

/// Collects the overrides of a route, in route order.
#[must_use]
pub fn extract_waypoint_overrides(waypoints: &[FlightPlanWaypoint]) -> Vec<WaypointNavOverride> {
    with_keys(waypoints)
        .filter_map(|(waypoint, ident, occurrence)| {
            let bare = WaypointNavOverride {
                ident,
                occurrence,
                ..WaypointNavOverride::default()
            };
            let filled = fill_override(bare.clone(), waypoint);
            (filled != bare).then_some(filled)
        })
        .collect()
}

/// Puts overrides back onto a route compiled from its ICAO text.
///
/// An override whose waypoint is no longer in the route is left out.
#[must_use]
pub fn apply_waypoint_overrides(
    overrides: &[WaypointNavOverride],
    waypoints: Vec<FlightPlanWaypoint>,
) -> Vec<FlightPlanWaypoint> {
    let indices: HashMap<(String, u32), usize> = with_keys(&waypoints)
        .enumerate()
        .map(|(idx, (_, ident, occurrence))| ((ident, occurrence), idx))
        .collect();
    let mut result = waypoints;
    for saved in overrides {
        let key = (saved.ident.to_ascii_uppercase(), saved.occurrence);
        if let Some(waypoint) = indices.get(&key).and_then(|idx| result.get_mut(*idx)) {
            apply_override(saved, waypoint);
        }
    }
    result
}

/// Pairs each waypoint with its Item 15 text and how often that text came before it.
fn with_keys(
    waypoints: &[FlightPlanWaypoint],
) -> impl Iterator<Item = (&FlightPlanWaypoint, String, u32)> {
    let mut seen: HashMap<String, u32> = HashMap::new();
    waypoints.iter().map(move |waypoint| {
        let text = icao_point_text(waypoint).to_ascii_uppercase();
        let count = seen.entry(text.clone()).or_default();
        let occurrence = *count;
        *count = count.wrapping_add(1);
        (waypoint, text, occurrence)
    })
}

fn fill_override(
    mut saved: WaypointNavOverride,
    waypoint: &FlightPlanWaypoint,
) -> WaypointNavOverride {
    saved.altitude_constraint_raw = waypoint
        .altitude_constraint
        .is_assigned()
        .then(|| waypoint.altitude_constraint.concise_label());
    saved.fly_over = waypoint.turn_type == WaypointTurnType::FlyOver;
    saved.turn_direction = match waypoint.turn_direction {
        WaypointTurnDirection::Auto => None,
        WaypointTurnDirection::Left => Some("Left".to_owned()),
        WaypointTurnDirection::Right => Some("Right".to_owned()),
    };
    saved.tot_utc_s = waypoint.tot_utc_s;
    if is_written_as_coordinates(waypoint, &saved.ident) {
        saved.exact_position = exact_position(waypoint.latitude_deg, waypoint.longitude_deg);
        saved.label = Some(waypoint.ident.clone());
        saved.name = Some(waypoint.name.clone()).filter(|name| !name.trim().is_empty());
    }
    saved
}

/// A point named by a fix and a bearing also counts as a coordinate, but its text starts with the
/// fix and places it exactly.
fn is_written_as_coordinates(waypoint: &FlightPlanWaypoint, text: &str) -> bool {
    waypoint.kind == WaypointKind::Coordinate && text.starts_with(|c: char| c.is_ascii_digit())
}

fn exact_position(latitude_deg: f64, longitude_deg: f64) -> Option<ExactPosition> {
    let is_valid =
        (-90.0..=90.0).contains(&latitude_deg) && (-180.0..=180.0).contains(&longitude_deg);
    is_valid.then(|| ExactPosition {
        latitude_e7: (latitude_deg * E7).round() as i32,
        longitude_e7: (longitude_deg * E7).round() as i32,
    })
}

fn apply_override(saved: &WaypointNavOverride, waypoint: &mut FlightPlanWaypoint) {
    if let Some(constraint) = saved
        .altitude_constraint_raw
        .as_deref()
        .and_then(parse_altitude_constraint)
        .filter(|constraint| *constraint != WaypointAltitudeConstraint::None)
    {
        waypoint.altitude_constraint = constraint;
        if waypoint.altitude_constraint_tag.is_empty() {
            waypoint.altitude_constraint_tag = constraint.concise_label();
        }
    }
    if saved.fly_over {
        waypoint.turn_type = WaypointTurnType::FlyOver;
    }
    match saved.turn_direction.as_deref() {
        Some("Left") => waypoint.turn_direction = WaypointTurnDirection::Left,
        Some("Right") => waypoint.turn_direction = WaypointTurnDirection::Right,
        _ => {}
    }
    waypoint.tot_utc_s = saved.tot_utc_s;
    if let Some(exact) = saved.exact_position {
        waypoint.latitude_deg = f64::from(exact.latitude_e7) / E7;
        waypoint.longitude_deg = f64::from(exact.longitude_e7) / E7;
    }
    if let Some(label) = &saved.label {
        waypoint.ident.clone_from(label);
    }
    if let Some(name) = &saved.name {
        waypoint.name.clone_from(name);
    }
}

#[cfg(test)]
mod tests;
