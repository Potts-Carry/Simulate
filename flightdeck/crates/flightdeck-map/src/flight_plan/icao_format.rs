//! Canonical ICAO Doc 4444 Field 15 route formatter preserving verbatim waypoint definitions,
//! speed/level changes, cruise climbs, route modifiers, SID/STAR runs, and airway compression.

use serde::{Deserialize, Serialize};

use crate::coords::normalize_longitude_deg;

use super::models::{FlightPlanWaypoint, LoadedProcedureSelection, WaypointKind};

/// Formatted ICAO departure, destination, and Field 15 route string.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormattedIcaoRoute {
    /// Formatted departure point token, if at least one non-missed waypoint exists.
    pub departure: Option<String>,
    /// Formatted destination point token, if at least two non-missed waypoints exist.
    pub destination: Option<String>,
    /// Space-separated ICAO Field 15 route string (`"DCT"` when interior route is empty).
    pub route_raw: String,
}

/// Formats flight-plan waypoints and active procedures into canonical ICAO route strings.
#[must_use]
pub fn format_icao_route(
    waypoints: &[FlightPlanWaypoint],
    dep_proc: Option<&LoadedProcedureSelection>,
    arr_proc: Option<&LoadedProcedureSelection>,
) -> FormattedIcaoRoute {
    let active: Vec<&FlightPlanWaypoint> = waypoints
        .iter()
        .filter(|wp| !wp.is_missed_approach)
        .collect();
    let Some(first) = active.first().copied() else {
        return FormattedIcaoRoute {
            departure: None,
            destination: None,
            route_raw: "DCT".to_owned(),
        };
    };
    let departure = Some(icao_point_text(first));
    if active.len() < 2 {
        return FormattedIcaoRoute {
            departure,
            destination: None,
            route_raw: "DCT".to_owned(),
        };
    }
    let destination = active.last().copied().map(icao_point_text);
    let end_idx = active.len().saturating_sub(1);
    let interior = active.get(1..end_idx).unwrap_or(&[]);
    let tokens = format_interior_tokens(interior, dep_proc, arr_proc);
    let route_raw = if tokens.is_empty() {
        "DCT".to_owned()
    } else {
        tokens.join(" ")
    };
    FormattedIcaoRoute {
        departure,
        destination,
        route_raw,
    }
}

fn format_interior_tokens(
    interior: &[&FlightPlanWaypoint],
    dep_proc: Option<&LoadedProcedureSelection>,
    arr_proc: Option<&LoadedProcedureSelection>,
) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut idx = 0_usize;
    while let Some(wp) = interior.get(idx).copied() {
        let tag = wp.airway_or_procedure_tag.trim();
        if tag.starts_with("SID ") {
            idx = emit_sid_run(interior, idx, tag, dep_proc, &mut tokens);
        } else if tag.starts_with("STAR ") {
            idx = emit_star_run(interior, idx, tag, arr_proc, &mut tokens);
        } else if is_enroute_airway_tag(wp, tag) {
            idx = emit_airway_run(interior, idx, tag, &mut tokens);
        } else if is_approach_cifp_waypoint(wp, tag) {
            idx = idx.wrapping_add(1);
        } else {
            emit_modifier_and_point(wp, &mut tokens);
            idx = idx.wrapping_add(1);
        }
    }
    tokens
}

fn emit_sid_run(
    interior: &[&FlightPlanWaypoint],
    start: usize,
    first_tag: &str,
    dep_proc: Option<&LoadedProcedureSelection>,
    tokens: &mut Vec<String>,
) -> usize {
    let mut end = start;
    while interior
        .get(end)
        .is_some_and(|w| w.airway_or_procedure_tag.trim().starts_with("SID "))
    {
        end = end.wrapping_add(1);
    }
    let proc_ident = dep_proc
        .map(|p| p.procedure_ident.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| first_tag.strip_prefix("SID ").unwrap_or(first_tag).trim());
    if !proc_ident.is_empty() {
        tokens.push(proc_ident.to_owned());
    }
    if let Some(exit_wp) = end.checked_sub(1).and_then(|i| interior.get(i)).copied() {
        emit_modifier_and_point(exit_wp, tokens);
    }
    end
}

fn emit_star_run(
    interior: &[&FlightPlanWaypoint],
    start: usize,
    first_tag: &str,
    arr_proc: Option<&LoadedProcedureSelection>,
    tokens: &mut Vec<String>,
) -> usize {
    let mut end = start;
    while interior
        .get(end)
        .is_some_and(|w| w.airway_or_procedure_tag.trim().starts_with("STAR "))
    {
        end = end.wrapping_add(1);
    }
    if let Some(entry_wp) = interior.get(start).copied() {
        emit_modifier_and_point(entry_wp, tokens);
    }
    let proc_ident = arr_proc
        .map(|p| p.procedure_ident.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| first_tag.strip_prefix("STAR ").unwrap_or(first_tag).trim());
    if !proc_ident.is_empty() {
        tokens.push(proc_ident.to_owned());
    }
    end
}

fn emit_airway_run(
    interior: &[&FlightPlanWaypoint],
    start: usize,
    tag: &str,
    tokens: &mut Vec<String>,
) -> usize {
    let mut end = start;
    while interior.get(end).is_some_and(|w| {
        !is_approach_cifp_waypoint(w, tag) && w.airway_or_procedure_tag.trim() == tag
    }) {
        end = end.wrapping_add(1);
    }
    tokens.push(tag.to_owned());
    if let Some(exit_wp) = end.checked_sub(1).and_then(|i| interior.get(i)).copied() {
        tokens.push(format_point_with_slc(exit_wp));
    }
    end
}

fn is_approach_cifp_waypoint(wp: &FlightPlanWaypoint, tag: &str) -> bool {
    wp.point_key.starts_with("cifp:") && !tag.starts_with("SID ") && !tag.starts_with("STAR ")
}

fn is_enroute_airway_tag(wp: &FlightPlanWaypoint, tag: &str) -> bool {
    !tag.is_empty()
        && !tag.starts_with("SID ")
        && !tag.starts_with("STAR ")
        && !wp.point_key.starts_with("cifp:")
}

fn emit_modifier_and_point(wp: &FlightPlanWaypoint, tokens: &mut Vec<String>) {
    if let Some(modifier) = wp
        .route_modifier
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        tokens.push(modifier.to_owned());
    }
    let formatted = format_point_with_slc(wp);
    if !formatted.is_empty() {
        tokens.push(formatted);
    }
}

fn format_point_with_slc(wp: &FlightPlanWaypoint) -> String {
    let base = icao_point_text(wp);
    let Some(slc) = wp
        .speed_level_change
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return base;
    };
    if let Some(rest) = slc.strip_prefix("C/") {
        format!("C/{base}/{rest}")
    } else {
        format!("{base}/{slc}")
    }
}

/// Writes one waypoint as Field 15 names it, without its speed and level.
#[must_use]
pub fn icao_point_text(wp: &FlightPlanWaypoint) -> String {
    if let Some(def) = wp
        .icao_definition
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return def.to_owned();
    }
    if wp.kind == WaypointKind::Coordinate {
        return format_icao_coordinate(wp.latitude_deg, wp.longitude_deg);
    }
    wp.ident.trim().to_owned()
}

/// Writes a position for Field 15 so that it differs from the text of its neighbours.
///
/// Field 15 has whole minutes only. Two points a mile apart can round to the same text, which
/// reads as one point; the next closest minute keeps them apart.
pub(super) fn distinct_icao_coordinate(
    lat_deg: f64,
    lon_deg: f64,
    neighbours: &[&FlightPlanWaypoint],
) -> String {
    let taken: Vec<String> = neighbours.iter().map(|w| icao_point_text(w)).collect();
    let cos_lat = lat_deg.to_radians().cos();
    let mut cells: Vec<(f64, String)> = Vec::new();
    for lat_step in [0.0, -1.0, 1.0] {
        for lon_step in [0.0, -1.0, 1.0] {
            let lat = (((lat_deg * 60.0).round() + lat_step) / 60.0).clamp(-90.0, 90.0);
            let lon = ((lon_deg * 60.0).round() + lon_step) / 60.0;
            let miss = (lat - lat_deg).hypot((lon - lon_deg) * cos_lat);
            cells.push((
                miss,
                format_icao_coordinate(lat, normalize_longitude_deg(lon)),
            ));
        }
    }
    cells.sort_by(|a, b| a.0.total_cmp(&b.0));
    cells
        .into_iter()
        .map(|(_, text)| text)
        .find(|text| !taken.contains(text))
        .unwrap_or_else(|| format_icao_coordinate(lat_deg, lon_deg))
}

/// Writes a position as Field 15 does, in whole minutes: `DDMM[N|S]DDDMM[E|W]`.
#[must_use]
pub fn format_icao_coordinate(lat_deg: f64, lon_deg: f64) -> String {
    let lat_clamped = lat_deg.clamp(-90.0, 90.0);
    let lon_clamped = lon_deg.clamp(-180.0, 180.0);
    let lat_h = if lat_clamped < 0.0 { 'S' } else { 'N' };
    let lon_h = if lon_clamped < 0.0 { 'W' } else { 'E' };
    let lat_total_min = (lat_clamped.abs() * 60.0).round() as u32;
    let lon_total_min = (lon_clamped.abs() * 60.0).round() as u32;
    let lat_d = lat_total_min / 60;
    let lat_m = lat_total_min % 60;
    let lon_d = lon_total_min / 60;
    let lon_m = lon_total_min % 60;
    format!("{lat_d:02}{lat_m:02}{lat_h}{lon_d:03}{lon_m:02}{lon_h}")
}
