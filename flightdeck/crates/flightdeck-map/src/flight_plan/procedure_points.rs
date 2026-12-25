//! Which points of a route belong to a departure, an arrival or an approach.

use super::models::{FlightPlanWaypoint, WaypointAltitudeConstraint};

/// Badge of a departure, before its name.
const DEPARTURE: &str = "SID ";
/// Badge of an arrival, before its name.
const ARRIVAL: &str = "STAR ";
/// Start of the key of a point that a procedure brought into the route.
const PROCEDURE_KEY: &str = "cifp:";

pub(crate) fn is_departure_point(point: &FlightPlanWaypoint) -> bool {
    point.airway_or_procedure_tag.trim().starts_with(DEPARTURE)
}

pub(crate) fn is_arrival_point(point: &FlightPlanWaypoint) -> bool {
    point.airway_or_procedure_tag.trim().starts_with(ARRIVAL)
}

/// Whether `point` is part of an approach, which Field 15 does not hold.
pub(super) fn is_approach_point(point: &FlightPlanWaypoint) -> bool {
    point.is_missed_approach
        || (point.point_key.starts_with(PROCEDURE_KEY)
            && !is_departure_point(point)
            && !is_arrival_point(point))
}

/// Leaves the points of `route` without the procedures that brought them.
///
/// A point with a published name stays as a point of the route. Runways and the points that only a
/// procedure knows, such as `CF22L`, have no name that Field 15 could give, so they go.
pub(super) fn dissolve_procedures(route: &mut Vec<FlightPlanWaypoint>) {
    route.retain(|point| !is_approach_point(point));
    route.retain_mut(|point| {
        if !is_departure_point(point) && !is_arrival_point(point) {
            return true;
        }
        let airway = point.airway_leg.as_ref().map(|leg| leg.airway.clone());
        point.airway_or_procedure_tag = airway.unwrap_or_default();
        if std::mem::take(&mut point.joins_procedure) {
            return true;
        }
        point.procedure_role_tag.clear();
        point.altitude_constraint_tag.clear();
        point.altitude_constraint = WaypointAltitudeConstraint::None;
        point.point_key = format!("route:{}", point.ident);
        has_published_name(point)
    });
}

fn has_published_name(point: &FlightPlanWaypoint) -> bool {
    (2..=5).contains(&point.ident.len()) && point.ident.bytes().all(|b| b.is_ascii_alphabetic())
}

/// Takes the departure out of `route`.
pub(crate) fn remove_departure(route: &mut Vec<FlightPlanWaypoint>) {
    remove(route, is_departure_point);
}

/// Takes the arrival out of `route`.
pub(crate) fn remove_arrival(route: &mut Vec<FlightPlanWaypoint>) {
    remove(route, is_arrival_point);
}

fn remove(route: &mut Vec<FlightPlanWaypoint>, is_part: fn(&FlightPlanWaypoint) -> bool) {
    route.retain_mut(|point| {
        if !is_part(point) {
            return true;
        }
        let airway = point.airway_leg.as_ref().map(|leg| leg.airway.clone());
        point.airway_or_procedure_tag = airway.unwrap_or_default();
        std::mem::take(&mut point.joins_procedure)
    });
}
