//! Waypoint replacement reconciliation, destination runway inference, and endpoint procedure cleanup.

use std::collections::HashSet;

use super::airway_leg::drop_broken_legs;
use super::models::{
    FlightPlanState, FlightPlanWaypoint, LoadedProcedureSelection, UnreadRouteText, WaypointKind,
};
use super::mutations::is_same_point;
use super::procedure_points::is_approach_point;

pub(super) fn apply_replaced_waypoints(
    mut next: FlightPlanState,
    old_waypoints: &[FlightPlanWaypoint],
    old_active_index: usize,
    mut updated: Vec<FlightPlanWaypoint>,
    explicit_destination_runway: Option<&str>,
    preferred_active_id: Option<&str>,
    preferred_active_index: Option<usize>,
) -> FlightPlanState {
    let before: Vec<&str> = old_waypoints.iter().map(|w| w.id.as_str()).collect();
    next.unread.follow_edit(&before, &updated);
    drop_repeated_points(&mut updated, &mut next.unread, next.body_radius_meters);
    next.active_waypoint_index = resolve_active_index(
        old_waypoints,
        old_active_index,
        &updated,
        preferred_active_id,
        preferred_active_index,
    );
    if updated.is_empty() {
        next.destination_runway = None;
    } else {
        reconcile_destination_runway(&mut next, &updated, explicit_destination_runway);
    }
    prune_absent_procedures(&mut next, &updated);
    drop_broken_legs(&mut updated);
    drop_early_truncation(&mut updated, next.unread.destination.is_none());
    next.waypoints = updated;
    next
}

/// The route does not fly from a point to that point, unless it stays there, or lands where it
/// started without a point between. What stands between the two in the text keeps them apart.
fn drop_repeated_points(
    route: &mut Vec<FlightPlanWaypoint>,
    unread: &mut UnreadRouteText,
    radius_meters: f64,
) {
    if route.len() <= 2 {
        return;
    }
    route.dedup_by(|repeated, point| {
        let is_repeated = is_same_point(point, repeated, radius_meters)
            && !is_approach_point(point)
            && !is_approach_point(repeated)
            && !modifiers(point).any(|word| word.starts_with("STAY"))
            && unread.words_after(Some(&point.id)).next().is_none();
        if is_repeated {
            unread.follow_replacement(&repeated.id, &point.id);
            take_changes(point, repeated);
        }
        is_repeated
    });
}

/// Lets what changes at the second of two equal points change at the first.
fn take_changes(point: &mut FlightPlanWaypoint, repeated: &mut FlightPlanWaypoint) {
    if repeated.speed_level_change.is_some() {
        point.speed_level_change = repeated.speed_level_change.take();
    }
    let changes = modifiers(repeated).filter(|word| *word != "DCT");
    let all: Vec<&str> = modifiers(point).chain(changes).collect();
    point.route_modifier = (!all.is_empty()).then(|| all.join(" "));
}

fn modifiers(point: &FlightPlanWaypoint) -> impl Iterator<Item = &str> {
    let modifiers = point.route_modifier.as_deref().unwrap_or_default();
    modifiers.split_whitespace()
}

/// `T` says that the text of the route stops there. A point that an edit put after it is part of
/// the text all the same.
fn drop_early_truncation(route: &mut [FlightPlanWaypoint], ends_at_point: bool) {
    let points = route.iter_mut().rev().filter(|w| !is_approach_point(w));
    for point in points.skip(1).skip(usize::from(ends_at_point)) {
        let Some(modifiers) = point.route_modifier.take() else {
            continue;
        };
        let kept: Vec<&str> = modifiers
            .split_whitespace()
            .filter(|word| *word != "T")
            .collect();
        point.route_modifier = (!kept.is_empty()).then(|| kept.join(" "));
    }
}

fn resolve_active_index(
    old_waypoints: &[FlightPlanWaypoint],
    old_active_index: usize,
    updated: &[FlightPlanWaypoint],
    preferred_active_id: Option<&str>,
    preferred_active_index: Option<usize>,
) -> usize {
    if updated.is_empty() {
        return 0;
    }
    if let Some(idx) = preferred_active_index {
        return idx;
    }
    if old_waypoints.len() <= 1 && updated.len() >= 2 {
        return 1;
    }
    let preserved_old = old_waypoints
        .get(old_active_index)
        .and_then(|old_wp| updated.iter().position(|w| w.id == old_wp.id));
    preferred_active_id
        .and_then(|pid| updated.iter().position(|w| w.id == pid))
        .or(preserved_old)
        .unwrap_or_else(|| usize::from(updated.len() >= 2))
}

fn reconcile_destination_runway(
    next: &mut FlightPlanState,
    updated: &[FlightPlanWaypoint],
    explicit: Option<&str>,
) {
    if let Some(rwy) = explicit.filter(|s| !s.is_empty()) {
        next.destination_runway = Some(rwy.to_owned());
        return;
    }
    let Some(dest_apt) = updated
        .iter()
        .rev()
        .find(|w| w.kind == WaypointKind::Airport && !w.runways.is_empty())
    else {
        next.destination_runway = None;
        return;
    };
    let keep_cur = next
        .destination_runway
        .as_ref()
        .is_some_and(|cur| dest_apt.runways.contains(cur));
    if !keep_cur {
        next.destination_runway = dest_apt.runways.first().cloned();
    }
}

fn prune_absent_procedures(next: &mut FlightPlanState, updated: &[FlightPlanWaypoint]) {
    let airport_idents: HashSet<String> = updated
        .iter()
        .filter(|w| w.kind == WaypointKind::Airport)
        .map(|w| w.ident.to_ascii_uppercase())
        .collect();
    let keeps = |sel: &Option<LoadedProcedureSelection>| {
        sel.as_ref()
            .is_some_and(|p| !airport_idents.contains(&p.airport_ident.to_ascii_uppercase()))
    };
    if keeps(&next.active_departure_procedure) {
        next.active_departure_procedure = None;
    }
    if keeps(&next.active_arrival_procedure) {
        next.active_arrival_procedure = None;
    }
    if keeps(&next.active_approach_procedure) {
        next.active_approach_procedure = None;
    }
}

pub(super) fn clear_mismatched_endpoint_procs(
    next: &mut FlightPlanState,
    replacing_origin: bool,
    replacing_dest: bool,
    ident_up: &str,
) {
    if replacing_origin {
        clear_dep_if_mismatch(next, Some(ident_up));
    }
    if replacing_dest {
        clear_arr_appr_if_mismatch(next, Some(ident_up));
    }
}

pub(super) fn clear_dep_if_mismatch(next: &mut FlightPlanState, origin_up: Option<&str>) {
    if next
        .active_departure_procedure
        .as_ref()
        .is_some_and(|p| Some(p.airport_ident.to_ascii_uppercase()).as_deref() != origin_up)
    {
        next.active_departure_procedure = None;
    }
}

pub(super) fn clear_arr_appr_if_mismatch(next: &mut FlightPlanState, dest_up: Option<&str>) {
    if next
        .active_arrival_procedure
        .as_ref()
        .is_some_and(|p| Some(p.airport_ident.to_ascii_uppercase()).as_deref() != dest_up)
    {
        next.active_arrival_procedure = None;
    }
    if next
        .active_approach_procedure
        .as_ref()
        .is_some_and(|p| Some(p.airport_ident.to_ascii_uppercase()).as_deref() != dest_up)
    {
        next.active_approach_procedure = None;
    }
}
