//! Route token normalization/dot-chain expansion (`SBJ.V3.MXE`) and `SID`/`STAR`/`IAP`
//! waypoint splicing with Longest-Common-Suffix deduplication and runway hint matching.

use crate::flight_plan::{
    FlightPlanWaypoint, WaypointAltitudeConstraint, WaypointKind, is_arrival_point,
    is_departure_point, normalize_ascii_route_ident, remove_arrival, remove_departure,
};

use super::models::{SpliceProcedureRequest, SpliceProcedureResult};
use super::procedure_points::{ProcedurePoint, cut, waypoints};

/// Normalizes route token strings and expands dot-chained airway expressions (`SBJ.V3.MXE` -> `["SBJ", "V3", "MXE"]`)
/// while keeping decimal slash/comma coordinates (`40.58/-74.70`, `38.39,-119.55`) intact.
#[must_use]
pub fn tokenize_route_tokens(raw_tokens: &[String]) -> Vec<String> {
    let mut flat = Vec::new();
    for raw in raw_tokens {
        let Some(norm) = normalize_ascii_route_ident(raw) else {
            continue;
        };
        let trimmed = norm.trim();
        if trimmed.is_empty() {
            continue;
        }
        for word in trimmed.split_whitespace() {
            match dotted_parts(word) {
                Some(parts) => flat.extend(parts.into_iter().map(str::to_owned)),
                None => flat.push(word.to_owned()),
            }
        }
    }
    flat
}

/// The words that dots join, or `None` when the dots are part of a position (`40.58N/074.70W`).
fn dotted_parts(word: &str) -> Option<Vec<&str>> {
    let parts: Vec<&str> = word.split('.').filter(|part| !part.is_empty()).collect();
    let has_letter = |part: &&&str| part.bytes().any(|b| b.is_ascii_alphabetic());
    let are_words = if word.contains(['/', ',']) {
        parts
            .iter()
            .all(|part| part.starts_with(|c: char| c.is_ascii_alphabetic()) && !part.contains(','))
    } else {
        parts.iter().filter(has_letter).count() >= 2
    };
    (parts.len() >= 2 && are_words).then_some(parts)
}

/// Splices assembled `SID`/`STAR`/Approach waypoints into `current_waypoints` with airport recovery,
/// up-to-4-fix suffix deduplication, metadata merge, missed approach insertion, and runway alignment.
#[must_use]
pub fn splice_procedure_waypoints(req: &SpliceProcedureRequest) -> SpliceProcedureResult {
    if req.raw_legs.is_empty() {
        return SpliceProcedureResult {
            waypoints: req.current_waypoints.clone(),
            explicit_runway: None,
        };
    }
    match req.kind {
        0 => splice_sid(req),
        1 => splice_star(req),
        _ => splice_approach(req),
    }
}

fn cut_route(
    legs: Vec<FlightPlanWaypoint>,
    start: Option<&str>,
    exit: Option<&str>,
) -> Vec<FlightPlanWaypoint> {
    let mut points = legs
        .into_iter()
        .map(|point| ProcedurePoint::Placed(Box::new(point)))
        .collect();
    cut(&mut points, start, exit);
    waypoints(points)
}

fn splice_sid(req: &SpliceProcedureRequest) -> SpliceProcedureResult {
    let mut current = req.current_waypoints.clone();
    let mut legs = req.raw_legs.clone();
    if req.keeps_ends {
        let exit = current
            .iter()
            .rfind(|w| w.airway_or_procedure_tag == req.short_badge);
        legs = cut_route(legs, None, exit.map(|w| w.ident.as_str()));
    }
    if let Some((_, on_the_way)) = legs.split_last() {
        leave_points_to(on_the_way, &mut current, is_departure_point);
    }
    remove_departure(&mut current);
    let insert_at =
        if let Some(dep_idx) = current.iter().position(|w| w.kind == WaypointKind::Airport) {
            dep_idx.wrapping_add(1)
        } else if let Some(apt) = req.airport_waypoint.clone() {
            current.insert(0, apt);
            1
        } else {
            0
        };
    join_departure(&mut current, insert_at, &req.short_badge, legs);
    SpliceProcedureResult {
        waypoints: current,
        explicit_runway: None,
    }
}

/// Where the procedure that is replaced joined the route, the new one may only pass. Its legs bring
/// that point, and the route would otherwise fly there twice.
fn leave_points_to(
    legs: &[FlightPlanWaypoint],
    route: &mut [FlightPlanWaypoint],
    is_part: fn(&FlightPlanWaypoint) -> bool,
) {
    for point in route.iter_mut().filter(|point| is_part(point)) {
        if legs.iter().any(|leg| leg.ident == point.ident) {
            point.joins_procedure = false;
        }
    }
}

/// Puts the legs of a departure at `insert_at`. A point that the route has already is not repeated:
/// the one after becomes the end of the departure.
pub(super) fn join_departure(
    route: &mut Vec<FlightPlanWaypoint>,
    insert_at: usize,
    short_badge: &str,
    mut legs: Vec<FlightPlanWaypoint>,
) {
    if let Some(previous) = insert_at.checked_sub(1).and_then(|i| route.get(i))
        && legs.first().is_some_and(|f| f.ident == previous.ident)
    {
        legs.remove(0);
    }
    if let Some(next) = route.get_mut(insert_at)
        && legs.last().is_some_and(|l| l.ident == next.ident)
        && let Some(last) = legs.pop()
    {
        take_over(next, last, short_badge);
    }
    route.splice(insert_at..insert_at, legs);
}

fn splice_star(req: &SpliceProcedureRequest) -> SpliceProcedureResult {
    let mut current = req.current_waypoints.clone();
    let mut legs = req.raw_legs.clone();
    if req.keeps_ends {
        let entry = current
            .iter()
            .find(|w| w.airway_or_procedure_tag == req.short_badge);
        legs = cut_route(legs, entry.map(|w| w.ident.as_str()), None);
    }
    if let Some((_, on_the_way)) = legs.split_first() {
        leave_points_to(on_the_way, &mut current, is_arrival_point);
    }
    remove_arrival(&mut current);
    let insert_at = if let Some(first_iap) = current.iter().position(|w| {
        !w.airway_or_procedure_tag.is_empty()
            && !w.airway_or_procedure_tag.starts_with("SID ")
            && w.point_key.starts_with("cifp:")
    }) {
        first_iap
    } else if let Some(dest_idx) = current
        .iter()
        .rposition(|w| w.kind == WaypointKind::Airport)
        .filter(|&i| i > 0)
    {
        dest_idx
    } else {
        current.len()
    };
    join_arrival(&mut current, insert_at, &req.short_badge, legs);
    SpliceProcedureResult {
        waypoints: current,
        explicit_runway: None,
    }
}

/// Puts the legs of an arrival at `insert_at`. A point that the route has already is not repeated:
/// the one before becomes the entry of the arrival.
pub(super) fn join_arrival(
    route: &mut Vec<FlightPlanWaypoint>,
    insert_at: usize,
    short_badge: &str,
    mut legs: Vec<FlightPlanWaypoint>,
) {
    if let Some(previous) = insert_at.checked_sub(1).and_then(|i| route.get_mut(i))
        && legs.first().is_some_and(|f| f.ident == previous.ident)
    {
        take_over(previous, legs.remove(0), short_badge);
    }
    if route.get(insert_at).map(|w| &w.ident) == legs.last().map(|w| &w.ident) {
        legs.pop();
    }
    route.splice(insert_at..insert_at, legs);
}

/// Makes a point of the route a part of the procedure. What the pilot set on it stays.
fn take_over(point: &mut FlightPlanWaypoint, leg: FlightPlanWaypoint, short_badge: &str) {
    point.joins_procedure = true;
    point.airway_or_procedure_tag = short_badge.to_owned();
    if point.altitude_constraint_tag.is_empty() {
        point.altitude_constraint_tag = leg.altitude_constraint_tag;
    }
    if point.altitude_constraint == WaypointAltitudeConstraint::None {
        point.altitude_constraint = leg.altitude_constraint;
    }
}

fn splice_approach(req: &SpliceProcedureRequest) -> SpliceProcedureResult {
    let mut current = req.current_waypoints.clone();
    current.retain(|w| {
        !w.is_missed_approach
            && !(w.point_key.starts_with("cifp:")
                && !w.airway_or_procedure_tag.starts_with("SID ")
                && !w.airway_or_procedure_tag.starts_with("STAR "))
    });
    let dest_idx = if let Some(existing) = current.iter().rposition(|w| {
        w.kind == WaypointKind::Airport
            && (w.ident == req.airport_ident || format!("K{}", w.ident) == req.airport_ident)
    }) {
        existing
    } else if let Some(apt) = req.airport_waypoint.clone() {
        current.push(apt);
        current.len().saturating_sub(1)
    } else {
        current.len()
    };

    let primary_legs: Vec<FlightPlanWaypoint> = req
        .raw_legs
        .iter()
        .filter(|w| !w.is_missed_approach)
        .cloned()
        .collect();
    let missed_legs: Vec<FlightPlanWaypoint> = req
        .raw_legs
        .iter()
        .filter(|w| w.is_missed_approach)
        .cloned()
        .collect();

    let overlap_count = longest_suffix_overlap(&current, dest_idx, &primary_legs);
    for i in 0..overlap_count {
        let target_idx = dest_idx.wrapping_sub(overlap_count).wrapping_add(i);
        if let (Some(dst), Some(src)) = (current.get_mut(target_idx), primary_legs.get(i)) {
            merge_approach_overlap_metadata(dst, src, &req.short_badge);
        }
    }

    let to_insert: Vec<FlightPlanWaypoint> = primary_legs.into_iter().skip(overlap_count).collect();
    let inserted_len = to_insert.len();
    current.splice(dest_idx..dest_idx, to_insert);
    let updated_dest_idx = dest_idx.wrapping_add(inserted_len);
    if !missed_legs.is_empty() {
        let missed_insert_at = updated_dest_idx.wrapping_add(1).min(current.len());
        current.splice(missed_insert_at..missed_insert_at, missed_legs);
    }

    let explicit_runway = req
        .associated_runway_designator
        .as_deref()
        .and_then(|hint| match_destination_runway(&current, hint));

    SpliceProcedureResult {
        waypoints: current,
        explicit_runway,
    }
}

fn longest_suffix_overlap(
    current: &[FlightPlanWaypoint],
    dest_idx: usize,
    primary_legs: &[FlightPlanWaypoint],
) -> usize {
    let max_overlap = 4_usize.min(dest_idx).min(primary_legs.len());
    for k in (1..=max_overlap).rev() {
        let tail_start = dest_idx.wrapping_sub(k);
        let tail = current.get(tail_start..dest_idx);
        let head = primary_legs.get(0..k);
        if let (Some(t), Some(h)) = (tail, head)
            && t.iter().zip(h.iter()).all(|(a, b)| a.ident == b.ident)
        {
            return k;
        }
    }
    0
}

fn merge_approach_overlap_metadata(
    dst: &mut FlightPlanWaypoint,
    src: &FlightPlanWaypoint,
    short_badge: &str,
) {
    if !src.altitude_constraint_tag.is_empty() {
        if dst.altitude_constraint_tag.is_empty() {
            dst.altitude_constraint_tag = src.altitude_constraint_tag.clone();
        } else if !dst
            .altitude_constraint_tag
            .contains(&src.altitude_constraint_tag)
        {
            dst.altitude_constraint_tag
                .push_str(&format!(" \u{00b7} {}", src.altitude_constraint_tag));
        }
    }
    if dst.altitude_constraint == WaypointAltitudeConstraint::None {
        dst.altitude_constraint = src.altitude_constraint;
    }
    if !src.procedure_role_tag.is_empty() {
        dst.procedure_role_tag = src.procedure_role_tag.clone();
    }
    dst.airway_or_procedure_tag = short_badge.to_owned();
}

fn match_destination_runway(waypoints: &[FlightPlanWaypoint], hint: &str) -> Option<String> {
    let dest_apt = waypoints
        .iter()
        .rev()
        .find(|w| w.kind == WaypointKind::Airport && !w.runways.is_empty())?;
    let stripped = hint.strip_prefix('0').unwrap_or(hint);
    dest_apt
        .runways
        .iter()
        .find(|r| *r == hint || *r == stripped)
        .cloned()
}
