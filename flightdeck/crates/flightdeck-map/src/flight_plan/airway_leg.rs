//! The legs of a route that an airway leads along.

use serde::{Deserialize, Serialize};

use super::models::FlightPlanWaypoint;

/// Start of the label that shows the lowest altitude of an airway.
const AIRWAY_ALTITUDE: &str = "MEA ";

/// The airway that leads to a point from the one before it.
///
/// It names both ends, because an edit can put another point on either side. The airway does not
/// lead there then.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AirwayLeg {
    /// Designator of the airway, such as `V3` or `UL607`.
    pub airway: String,
    /// Identifier of the point where the leg starts.
    pub from: String,
    /// Identifier of the point where the leg ends.
    pub to: String,
}

impl AirwayLeg {
    fn joins(&self, previous: &str, point: &str) -> bool {
        self.from.eq_ignore_ascii_case(previous) && self.to.eq_ignore_ascii_case(point)
    }
}

/// The airway that leads from `previous` to `point`, if one does.
pub(super) fn airway_between<'a>(
    previous: &FlightPlanWaypoint,
    point: &'a FlightPlanWaypoint,
) -> Option<&'a str> {
    let leg = point.airway_leg.as_ref()?;
    leg.joins(&previous.ident, &point.ident)
        .then_some(leg.airway.as_str())
}

/// Forgets every airway that an edit has cut from one of its ends.
pub(super) fn drop_broken_legs(route: &mut [FlightPlanWaypoint]) {
    let mut previous: Option<String> = None;
    for point in route {
        let is_whole = previous.as_deref().is_some_and(|before| {
            point
                .airway_leg
                .as_ref()
                .is_some_and(|leg| leg.joins(before, &point.ident))
        });
        if !is_whole {
            set_leg(point, None);
        }
        previous = Some(point.ident.clone());
    }
}

/// `route` flown the other way. A leg then leads to the point where it started.
pub(super) fn turned_around(route: &[FlightPlanWaypoint]) -> Vec<FlightPlanWaypoint> {
    let mut turned = Vec::with_capacity(route.len());
    let mut leg_back = None;
    let mut is_direct_back = false;
    for point in route.iter().rev() {
        let mut point = point.clone();
        let leg = point.airway_leg.clone();
        let is_direct = point.route_modifier.as_deref().is_some_and(starts_direct);
        set_leg(&mut point, leg_back.take());
        // Changes of speed, level and rules, stays and times belong to the direction they were
        // planned in.
        point.route_modifier = is_direct_back.then(|| "DCT".to_owned());
        point.speed_level_change = None;
        point.tot_utc_s = None;
        leg_back = leg.map(|leg| AirwayLeg {
            airway: leg.airway,
            from: leg.to,
            to: leg.from,
        });
        is_direct_back = is_direct;
        turned.push(point);
    }
    turned
}

fn starts_direct(modifiers: &str) -> bool {
    modifiers
        .split_whitespace()
        .any(|word| word.eq_ignore_ascii_case("DCT"))
}

/// Changes the airway that leads to `point`, with the badge and the altitude that show it.
fn set_leg(point: &mut FlightPlanWaypoint, leg: Option<AirwayLeg>) {
    let old = std::mem::replace(&mut point.airway_leg, leg);
    let shows_old = old.is_some_and(|old| old.airway == point.airway_or_procedure_tag);
    let badge = point.airway_leg.as_ref().map(|leg| leg.airway.as_str());
    if shows_old || point.airway_or_procedure_tag.is_empty() {
        point.airway_or_procedure_tag = badge.unwrap_or_default().to_owned();
    }
    if point.airway_leg.is_none() && point.altitude_constraint_tag.starts_with(AIRWAY_ALTITUDE) {
        point.altitude_constraint_tag.clear();
    }
}
