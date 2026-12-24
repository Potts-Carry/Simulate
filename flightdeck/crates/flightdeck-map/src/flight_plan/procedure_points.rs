//! Which points of a route belong to a departure, an arrival or an airway.

use super::models::FlightPlanWaypoint;

/// Badge of a departure, before its name.
const DEPARTURE: &str = "SID ";
/// Badge of an arrival, before its name.
const ARRIVAL: &str = "STAR ";
/// Key of a point that an airway led to, before the airway and the point.
const AIRWAY_KEY: &str = "cifp-awy:";
/// Key of a point that only a procedure brought into the route.
const PROCEDURE_KEY: &str = "cifp:";

pub(crate) fn is_departure_point(point: &FlightPlanWaypoint) -> bool {
    point.airway_or_procedure_tag.trim().starts_with(DEPARTURE)
}

pub(crate) fn is_arrival_point(point: &FlightPlanWaypoint) -> bool {
    point.airway_or_procedure_tag.trim().starts_with(ARRIVAL)
}

/// The airway that led to `point`, also after a procedure has taken the point over.
pub(crate) fn airway_to(point: &FlightPlanWaypoint) -> Option<&str> {
    let (airway, _) = point.point_key.strip_prefix(AIRWAY_KEY)?.split_once(':')?;
    Some(airway)
}

/// Takes the departure out of `route`.
pub(crate) fn remove_departure(route: &mut Vec<FlightPlanWaypoint>) {
    remove(route, is_departure_point);
}

/// Takes the arrival out of `route`.
pub(crate) fn remove_arrival(route: &mut Vec<FlightPlanWaypoint>) {
    remove(route, is_arrival_point);
}

/// A procedure starts or ends at a point that the route may have had before. That point stays.
fn remove(route: &mut Vec<FlightPlanWaypoint>, is_part: fn(&FlightPlanWaypoint) -> bool) {
    route.retain_mut(|point| {
        if !is_part(point) {
            return true;
        }
        point.airway_or_procedure_tag = airway_to(point).unwrap_or_default().to_owned();
        !point.point_key.starts_with(PROCEDURE_KEY)
    });
}
