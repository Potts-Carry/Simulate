//! Routes met between the points they name, for clearances that join a filed route on an airway.

#[cfg(test)]
mod tests;

use crate::icao::{RouteToken, is_procedure_name};

/// Navigation data that route text is read with.
pub trait RouteData {
    /// The points of an airway from one point to another, both included, in flying order. `None`
    /// when the airway is not known or does not connect them.
    fn airway_points(&self, airway: &str, from: &str, to: &str) -> Option<Vec<String>>;

    /// Whether the data has the navaids and fixes of the country that `aerodrome` is in.
    fn covers(&self, _aerodrome: &str) -> bool {
        false
    }

    /// Whether an aerodrome, a navaid or a fix has this name.
    fn has_point(&self, _name: &str) -> bool {
        false
    }
}

/// Airway data alone, which knows no names of points.
impl<F> RouteData for F
where
    F: Fn(&str, &str, &str) -> Option<Vec<String>>,
{
    fn airway_points(&self, airway: &str, from: &str, to: &str) -> Option<Vec<String>> {
        self(airway, from, to)
    }
}

/// The data of a caller without any. Routes then meet only at the points they name.
#[must_use]
pub fn no_airways(_airway: &str, _from: &str, _to: &str) -> Option<Vec<String>> {
    None
}

/// Goes on along the `filed` route from where the last word of `route` meets it, at a point it
/// names or on one of its airways.
///
/// A route that does not meet the filed one is a way to its start, so all of the filed route
/// follows, without the departure procedure that the new words replace. Returns the point in that
/// case: without airway data it can still lie on the filed route, so the pilot has to look.
pub(crate) fn continue_as_filed(
    route: &mut Vec<String>,
    filed: &[String],
    data: &dyn RouteData,
) -> Option<String> {
    if route.last().is_some_and(|word| word == "DCT") {
        route.pop();
    }
    let Some(last) = route.last().map(|word| point_name(word)) else {
        route.extend_from_slice(filed);
        return None;
    };
    if let Some(rest) = route_from(filed, &last, data) {
        route.pop();
        route.extend(rest);
        return None;
    }
    route.extend(
        filed
            .iter()
            .skip_while(|word| *word == "DCT" || is_procedure_name(word))
            .cloned(),
    );
    (!is_procedure_name(&last)).then_some(last)
}

/// `route` from `point` on.
pub(crate) fn route_from(
    route: &[String],
    point: &str,
    data: &dyn RouteData,
) -> Option<Vec<String>> {
    if let Some(at) = position_of(route, point) {
        return route.get(at..).map(<[String]>::to_vec);
    }
    let leg = leg_through(route, point, data)?;
    let rest = route.get(leg.saturating_add(1)..)?;
    Some(
        core::iter::once(point.to_owned())
            .chain(rest.iter().cloned())
            .collect(),
    )
}

/// `route` up to and including `point`.
pub(crate) fn route_to(route: &[String], point: &str, data: &dyn RouteData) -> Option<Vec<String>> {
    if let Some(at) = position_of(route, point) {
        return route.get(..=at).map(<[String]>::to_vec);
    }
    let leg = leg_through(route, point, data)?;
    let mut flown = route.get(..=leg.saturating_add(1))?.to_vec();
    flown.push(point.to_owned());
    Some(flown)
}

/// The route with every known airway spelled out as the points along it.
pub(crate) fn spelled_out(route: &[String], data: &dyn RouteData) -> Vec<String> {
    let mut points = Vec::with_capacity(route.len());
    let mut words = route;
    while let [first, rest @ ..] = words {
        points.push(first.clone());
        words = rest;
        if let [airway, to, ..] = rest
            && let Some(along) = data.airway_points(airway, &point_name(first), &point_name(to))
            && let [_, between @ .., _] = along.as_slice()
        {
            points.extend_from_slice(between);
            words = rest.get(1..).unwrap_or_default();
        }
    }
    points
}

/// A route word without the change of speed and level it may carry.
pub(crate) fn point_name(word: &str) -> String {
    RouteToken::parse(word).map_or_else(|_| word.to_owned(), |token| token.point_only_for_navlog())
}

fn position_of(route: &[String], point: &str) -> Option<usize> {
    route.iter().position(|word| point_name(word) == point)
}

/// Where the leg `from`, airway, `to` starts that passes `point` between its ends.
fn leg_through(route: &[String], point: &str, data: &dyn RouteData) -> Option<usize> {
    route.windows(3).position(|leg| {
        let [from, airway, to] = leg else {
            return false;
        };
        data.airway_points(airway, &point_name(from), &point_name(to))
            .is_some_and(|along| along.iter().any(|passed| passed == point))
    })
}
