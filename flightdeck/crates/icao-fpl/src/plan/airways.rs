//! Routes met between the points they name, for clearances that join a filed route on an airway.

#[cfg(test)]
mod tests;

use crate::icao::RouteToken;

/// Looks up the points of an airway from one point to another, both included, in flying order:
/// `(airway, from, to)`. `None` when the airway is not known or does not connect them.
pub type AirwayPoints<'a> = dyn Fn(&str, &str, &str) -> Option<Vec<String>> + 'a;

/// The lookup of a caller without airway data. Routes then meet only at the points they name.
#[must_use]
pub fn no_airways(_airway: &str, _from: &str, _to: &str) -> Option<Vec<String>> {
    None
}

/// Published departures and arrivals are filed as letters followed by a revision digit (`PORTT4`).
/// No airway, fix, or navaid is spelled with three or more letters and one final digit.
pub(crate) fn is_procedure_name(word: &str) -> bool {
    word.strip_suffix(|c: char| c.is_ascii_digit())
        .is_some_and(|stem| stem.len() >= 3 && stem.bytes().all(|b| b.is_ascii_uppercase()))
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
    airways: &AirwayPoints<'_>,
) -> Option<String> {
    if route.last().is_some_and(|word| word == "DCT") {
        route.pop();
    }
    let Some(last) = route.last().map(|word| point_name(word)) else {
        route.extend_from_slice(filed);
        return None;
    };
    if let Some(rest) = route_from(filed, &last, airways) {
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
    airways: &AirwayPoints<'_>,
) -> Option<Vec<String>> {
    if let Some(at) = position_of(route, point) {
        return route.get(at..).map(<[String]>::to_vec);
    }
    let leg = leg_through(route, point, airways)?;
    let rest = route.get(leg.saturating_add(1)..)?;
    Some(
        core::iter::once(point.to_owned())
            .chain(rest.iter().cloned())
            .collect(),
    )
}

/// `route` up to and including `point`.
pub(crate) fn route_to(
    route: &[String],
    point: &str,
    airways: &AirwayPoints<'_>,
) -> Option<Vec<String>> {
    if let Some(at) = position_of(route, point) {
        return route.get(..=at).map(<[String]>::to_vec);
    }
    let leg = leg_through(route, point, airways)?;
    let mut flown = route.get(..=leg.saturating_add(1))?.to_vec();
    flown.push(point.to_owned());
    Some(flown)
}

/// The route with every known airway spelled out as the points along it.
pub(crate) fn spelled_out(route: &[String], airways: &AirwayPoints<'_>) -> Vec<String> {
    let mut points = Vec::with_capacity(route.len());
    let mut words = route;
    while let [first, rest @ ..] = words {
        points.push(first.clone());
        words = rest;
        if let [airway, to, ..] = rest
            && let Some(along) = airways(airway, &point_name(first), &point_name(to))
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
fn leg_through(route: &[String], point: &str, airways: &AirwayPoints<'_>) -> Option<usize> {
    route.windows(3).position(|leg| {
        let [from, airway, to] = leg else {
            return false;
        };
        airways(airway, &point_name(from), &point_name(to))
            .is_some_and(|along| along.iter().any(|passed| passed == point))
    })
}
