//! The outline of an area, for drawing it on a map.

use great_circle::{Arc, LatLon, METRES_PER_NM, Sphere};
use i_overlay::{core::fill_rule::FillRule, float::simplify::SimplifyShape};
use serde::Serialize;

use super::plan::Place;
use super::reach::AreaBox;
use super::{ROUTE_AIRPORT_NM, ROUTE_SIDE_NM};

/// Longitudes and latitudes in degrees, one behind the other.
pub type Line = Vec<[f64; 2]>;

/// How a place looks on a map.
///
/// Longitudes go past ±180° where a route or a circle crosses that meridian. A box is split there.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Outline {
    /// The edge of everything it covers, in one piece where its parts overlap: polygons of closed
    /// rings, the coordinates of a `GeoJSON` `MultiPolygon`. A route that comes back to its start
    /// leaves a hole.
    pub edge: Vec<Vec<Line>>,
    /// The way of a route along its great circles; empty for other places.
    pub path: Line,
}

/// Longest straight piece along a leg or the edge of a box. A leg is an arc, and a renderer draws
/// straight pieces.
const LEG_STEP_NM: f64 = 40.0;
const BOX_STEP_DEG: f64 = 5.0;
const CIRCLE_CORNERS: usize = 64;

impl Place {
    /// Draws the place.
    #[must_use]
    pub fn outline(&self) -> Outline {
        let (parts, path) = match self {
            Self::Named { .. } => (
                self.boxes().iter().flat_map(box_rings).collect(),
                Line::new(),
            ),
            Self::Around { centre, radius_nm } => {
                (vec![circle(at(centre), *radius_nm)], Line::new())
            }
            Self::Route { places, airports } => (route_parts(places, airports), path_of(places)),
        };
        let mut edge = parts.simplify_shape(FillRule::NonZero);
        for ring in edge.iter_mut().flatten() {
            ring.extend(ring.first().copied());
        }
        Outline { edge, path }
    }
}

fn at([lat, lon]: &[f64; 2]) -> LatLon {
    LatLon::new(*lat, *lon)
}

fn circle(centre: LatLon, radius_nm: f64) -> Line {
    Sphere::EARTH.circle(centre, radius_nm * METRES_PER_NM, CIRCLE_CORNERS)
}

/// The corridor: a strip along each leg, a circle at each place, and a wider one at each airport.
/// All of them run clockwise, so that none takes a piece out of another.
fn route_parts(places: &[[f64; 2]], airports: &[[f64; 2]]) -> Vec<Line> {
    let Some(start) = places.first().or(airports.first()).map(at) else {
        return Vec::new();
    };
    let strips = legs(places).filter_map(|(from, to)| strip(from, to));
    let bends = places
        .iter()
        .map(|place| (circle(at(place), ROUTE_SIDE_NM), at(place)));
    let ends = airports
        .iter()
        .map(|airport| (circle(at(airport), ROUTE_AIRPORT_NM), at(airport)));
    strips
        .chain(bends)
        .chain(ends)
        .map(|(ring, own)| {
            // Each part counts its longitudes from its own place; all have to count from one.
            let shift = start.lon_deg + start.degrees_east_to(own) - own.lon_deg;
            ring.into_iter()
                .map(|[lon, lat]| [lon + shift, lat])
                .collect()
        })
        .collect()
}

fn legs(places: &[[f64; 2]]) -> impl Iterator<Item = (LatLon, LatLon)> {
    let ends = places.iter().zip(places.iter().skip(1));
    ends.map(|(from, to)| (at(from), at(to)))
}

/// Places along a leg from its start to its end; none when it has no length.
fn along(from: LatLon, to: LatLon) -> Vec<LatLon> {
    let leg = Arc::between(from, to);
    let length_nm = Sphere::EARTH.nautical_miles(leg.length_rad());
    if !length_nm.is_finite() || length_nm < 0.01 {
        return Vec::new();
    }
    let pieces = (length_nm / LEG_STEP_NM).ceil().clamp(1.0, 500.0) as u32;
    (0..=pieces)
        .map(|piece| leg.at(leg.length_rad() * f64::from(piece) / f64::from(pieces)))
        .collect()
}

fn path_of(places: &[[f64; 2]]) -> Line {
    let Some(start) = places.first().map(at) else {
        return Line::new();
    };
    let mut path: Line = legs(places)
        .flat_map(|(from, to)| along(from, to))
        .map(|place| [start.lon_deg + start.degrees_east_to(place), place.lat_deg])
        .collect();
    path.dedup();
    path
}

/// The strip along a leg, and the place its longitudes count from.
fn strip(from: LatLon, to: LatLon) -> Option<(Line, LatLon)> {
    let places = along(from, to);
    let last = places.len().checked_sub(1)?;
    let (mut left, mut right) = (Line::new(), Line::new());
    for (index, place) in places.into_iter().enumerate() {
        // At its end the arc has no direction any more, only the one it came with.
        let course_deg = if index < last {
            place.initial_bearing_deg(to)
        } else {
            place.initial_bearing_deg(from) + 180.0
        };
        for (side, turn_deg) in [(&mut left, -90.0), (&mut right, 90.0)] {
            let edge = Sphere::EARTH.destination(
                place,
                course_deg + turn_deg,
                ROUTE_SIDE_NM * METRES_PER_NM,
            );
            side.push([from.lon_deg + from.degrees_east_to(edge), edge.lat_deg]);
        }
    }
    left.extend(right.into_iter().rev());
    Some((left, from))
}

/// The edge of a box, clockwise from its south-west corner.
fn box_rings(area: &AreaBox) -> Vec<Line> {
    let halves = if area.west < area.east {
        vec![(area.west, area.east)]
    } else {
        vec![(area.west, 180.0), (-180.0, area.east)]
    };
    halves
        .into_iter()
        .filter(|(west, east)| west < east)
        .map(|(west, east)| {
            let steps = ((east - west) / BOX_STEP_DEG).ceil().clamp(1.0, 72.0) as u32;
            let mut north: Line = (0..=steps)
                .map(|step| {
                    let part = f64::from(step) / f64::from(steps);
                    [west + (east - west) * part, area.north]
                })
                .collect();
            let south = north.iter().rev().map(|[lon, _]| [*lon, area.south]);
            let south: Line = south.collect();
            north.extend(south);
            north
        })
        .collect()
}

#[cfg(test)]
mod tests;
