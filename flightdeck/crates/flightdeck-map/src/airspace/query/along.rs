//! Airspace crossed by a planned route.

mod reader;

#[cfg(test)]
mod tests;

pub use reader::RouteAirspaceReader;

use super::super::ChartedLimit;
use super::InspectedAirspaceHit;

/// Longest distance between two looks at the chart, so that a small area is not stepped over.
const STEP_NM: f64 = 0.25;

/// Looks taken along a route at most. Beyond 500 NM the steps grow instead.
const MAX_STEPS: f64 = 2_000.0;

/// Halvings of a step to find where an airspace begins or ends, to within about 50 ft.
const BOUNDARY_HALVINGS: usize = 5;

/// A stretch of the route inside one airspace, at any altitude.
#[derive(Clone, Debug, PartialEq)]
pub struct AirspaceCrossing {
    /// Stable airspace key.
    pub airspace_key: String,
    /// Display name.
    pub name: String,
    /// Single-token class such as `B`, `D`, `R` or `MOA`.
    pub class_code: String,
    /// Subtype, or for a temporary restriction whether it is in effect.
    pub local_type: String,
    /// Times of use, when published.
    pub hours: String,
    /// Published vertical limits as text.
    pub altitude_summary: String,
    /// Floor.
    pub floor: ChartedLimit,
    /// Ceiling.
    pub ceiling: ChartedLimit,
    /// Controlling agency, when published.
    pub agency: String,
    /// Distance from departure at entry in nautical miles.
    pub start_nm: f64,
    /// Distance from departure at exit in nautical miles.
    pub end_nm: f64,
    /// A position inside, halfway between entry and exit, where the chart answers with this
    /// airspace.
    pub inside: RouteSample,
}

/// One position of the route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteSample {
    /// Distance from departure in nautical miles.
    pub distance_nm: f64,
    /// Latitude in degrees.
    pub lat_deg: f64,
    /// Longitude in degrees.
    pub lon_deg: f64,
}

/// Traces controlled and special-use airspace over or under the route, in order of entry.
///
/// `hits_at` answers with every airspace containing a position. Class E and the en-route blankets
/// are left out: they cover nearly every route and change nothing a pilot does. Neighbouring
/// sectors meet without a gap, because each boundary is searched for between two looks.
pub fn trace_crossings(
    route: &[RouteSample],
    mut hits_at: impl FnMut(&RouteSample) -> Vec<InspectedAirspaceHit>,
) -> Vec<AirspaceCrossing> {
    let (Some(first), Some(last)) = (route.first(), route.last()) else {
        return Vec::new();
    };
    let length_nm = last.distance_nm - first.distance_nm;
    let steps = (length_nm / STEP_NM).ceil().clamp(1.0, MAX_STEPS) as usize;
    let mut crossings: Vec<AirspaceCrossing> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut previous: Option<RouteSample> = None;
    for step in 0..=steps {
        let distance_nm = first.distance_nm + length_nm * step as f64 / steps as f64;
        let Some(sample) = position_at(route, distance_nm) else {
            continue;
        };
        let hits: Vec<_> = hits_at(&sample).into_iter().filter(matters).collect();
        let mut still_open = Vec::with_capacity(hits.len());
        for hit in &hits {
            let known = open
                .iter()
                .copied()
                .find(|&index| crossings.get(index).is_some_and(|c| c.is_same(hit)));
            let index = known.unwrap_or(crossings.len());
            match crossings.get_mut(index) {
                Some(crossing) => crossing.end_nm = sample.distance_nm,
                None => {
                    let mut crossing = AirspaceCrossing::entered(hit, sample);
                    if let Some(outside) = previous {
                        crossing.start_nm =
                            boundary_nm(route, &sample, &outside, |s| crossing.holds(&hits_at(s)));
                    }
                    crossings.push(crossing);
                }
            }
            still_open.push(index);
        }
        for index in open.iter().filter(|index| !still_open.contains(index)) {
            if let (Some(crossing), Some(inside)) = (crossings.get_mut(*index), previous) {
                crossing.end_nm =
                    boundary_nm(route, &inside, &sample, |s| crossing.holds(&hits_at(s)));
            }
        }
        open = still_open;
        previous = Some(sample);
    }
    for crossing in &mut crossings {
        let middle_nm = f64::midpoint(crossing.start_nm, crossing.end_nm);
        if let Some(middle) = position_at(route, middle_nm) {
            crossing.inside = middle;
        }
    }
    crossings
}

/// Position on the route, straight in latitude and longitude between its points.
fn position_at(route: &[RouteSample], distance_nm: f64) -> Option<RouteSample> {
    let after = route.partition_point(|point| point.distance_nm < distance_nm);
    let Some(next) = route.get(after) else {
        return route.last().copied();
    };
    let Some(before) = after.checked_sub(1).and_then(|index| route.get(index)) else {
        return Some(*next);
    };
    let part = (distance_nm - before.distance_nm) / (next.distance_nm - before.distance_nm);
    // The short way round, also across the antimeridian.
    let turn = (next.lon_deg - before.lon_deg + 540.0).rem_euclid(360.0) - 180.0;
    Some(RouteSample {
        distance_nm,
        lat_deg: before.lat_deg + (next.lat_deg - before.lat_deg) * part,
        lon_deg: (before.lon_deg + turn * part + 540.0).rem_euclid(360.0) - 180.0,
    })
}

/// Distance of the boundary between a position inside an airspace and one outside of it.
///
/// Answers with the outside of the last interval, so that a crossing is never drawn too short.
fn boundary_nm(
    route: &[RouteSample],
    inside: &RouteSample,
    outside: &RouteSample,
    mut is_inside: impl FnMut(&RouteSample) -> bool,
) -> f64 {
    let (mut inside_nm, mut outside_nm) = (inside.distance_nm, outside.distance_nm);
    for _ in 0..BOUNDARY_HALVINGS {
        let middle_nm = f64::midpoint(inside_nm, outside_nm);
        if position_at(route, middle_nm).is_some_and(|sample| is_inside(&sample)) {
            inside_nm = middle_nm;
        } else {
            outside_nm = middle_nm;
        }
    }
    outside_nm
}

impl AirspaceCrossing {
    fn entered(hit: &InspectedAirspaceHit, at: RouteSample) -> Self {
        Self {
            airspace_key: hit.airspace_key.clone(),
            name: hit.name.clone(),
            class_code: hit.class_code.clone(),
            local_type: hit.local_type.clone(),
            hours: hit.hours.clone(),
            altitude_summary: hit.altitude_summary.clone(),
            floor: ChartedLimit::floor(hit),
            ceiling: ChartedLimit::ceiling(hit),
            agency: hit.agency.clone(),
            start_nm: at.distance_nm,
            end_nm: at.distance_nm,
            inside: at,
        }
    }

    fn holds(&self, hits: &[InspectedAirspaceHit]) -> bool {
        hits.iter().any(|hit| self.is_same(hit))
    }

    fn is_same(&self, hit: &InspectedAirspaceHit) -> bool {
        self.airspace_key == hit.airspace_key
            && self.name == hit.name
            && self.floor == ChartedLimit::floor(hit)
            && self.ceiling == ChartedLimit::ceiling(hit)
    }
}

fn matters(hit: &InspectedAirspaceHit) -> bool {
    !hit.is_enroute_blanket && is_acted_on(&hit.class_code)
}

/// False for airspace that covers nearly every route and changes nothing a pilot does.
fn is_acted_on(class_code: &str) -> bool {
    !matches!(class_code, "E" | "G" | "ARTCC" | "FIR" | "UIR" | "ADIZ")
}

/// True for prohibited areas and temporary flight restrictions, which a flight stays out of
/// whatever its rules and equipment.
#[must_use]
pub fn is_restriction(class_code: &str) -> bool {
    matches!(class_code, "P" | "TFR")
}
