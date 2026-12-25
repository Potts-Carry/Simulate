//! The points of a procedure in the order they are flown, with the ones that have no position.

use crate::flight_plan::FlightPlanWaypoint;

/// A point that a procedure names.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ProcedurePoint {
    /// It has a position, so it can be a point of a route.
    Placed(Box<FlightPlanWaypoint>),
    /// The navigation data has only its name.
    Missing(String),
}

impl ProcedurePoint {
    pub(super) fn ident(&self) -> &str {
        match self {
            Self::Placed(point) => &point.ident,
            Self::Missing(ident) => ident,
        }
    }

    pub(super) const fn placed(&self) -> Option<&FlightPlanWaypoint> {
        match self {
            Self::Placed(point) => Some(point),
            Self::Missing(_) => None,
        }
    }

    pub(super) const fn placed_mut(&mut self) -> Option<&mut FlightPlanWaypoint> {
        match self {
            Self::Placed(point) => Some(point),
            Self::Missing(_) => None,
        }
    }
}

/// Cuts off what lies before the point `start` and after the point `exit`, where the procedure has
/// them. Returns whether it has more points than that.
///
/// The route itself has such a point, so it is not missing when it has no position here.
pub(super) fn cut(
    points: &mut Vec<ProcedurePoint>,
    start: Option<&str>,
    exit: Option<&str>,
) -> bool {
    let is_named =
        |point: &ProcedurePoint, name: &str| point.ident().eq_ignore_ascii_case(name.trim());
    let mut is_cut = false;
    if let Some(place) = start.and_then(|name| points.iter().position(|p| is_named(p, name))) {
        let is_missing = points.get(place).is_some_and(|p| p.placed().is_none());
        points.drain(..place.saturating_add(usize::from(is_missing)));
        is_cut = place > 0;
    }
    if let Some(place) = exit.and_then(|name| points.iter().rposition(|p| is_named(p, name))) {
        let is_placed = points.get(place).is_some_and(|p| p.placed().is_some());
        is_cut |= place.wrapping_add(1) < points.len();
        points.truncate(place.saturating_add(usize::from(is_placed)));
    }
    is_cut
}

/// The points that a route can have.
pub(super) fn waypoints(points: Vec<ProcedurePoint>) -> Vec<FlightPlanWaypoint> {
    points
        .into_iter()
        .filter_map(|point| match point {
            ProcedurePoint::Placed(point) => Some(*point),
            ProcedurePoint::Missing(_) => None,
        })
        .collect()
}

/// Which points of `procedure` have no position, in words. `None` when all have one.
pub(super) fn missing_note(points: &[ProcedurePoint], procedure: &str) -> Option<String> {
    let mut names: Vec<&str> = Vec::new();
    for point in points {
        if point.placed().is_none() && !names.contains(&point.ident()) {
            names.push(point.ident());
        }
    }
    let (last, others) = names.split_last()?;
    Some(if others.is_empty() {
        format!(
            "{procedure} goes through {last}, which has no position in the navigation data. The \
             route leaves it out."
        )
    } else {
        format!(
            "{procedure} goes through {} and {last}, which have no position in the navigation \
             data. The route leaves them out.",
            others.join(", ")
        )
    })
}
