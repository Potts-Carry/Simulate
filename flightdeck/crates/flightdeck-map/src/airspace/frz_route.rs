//! Where a route meets the Washington, DC Flight Restricted Zone.
//!
//! Legs and edges of the zone are great circles, and the zone is only checked in plan view.

#[cfg(test)]
mod tests;

use glam::DVec3;
use world_core::GeodeticPosition;

use super::fir_adiz::frz_polygons;
use super::query::geom::{METRES_PER_NM, point_in_polygons};
use crate::route_editor::EARTH_MEAN_RADIUS_M;

/// A position in degrees, latitude first.
pub type LatLon = (f64, f64);

/// What a route has to do with the zone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrzContact {
    /// The first point is inside.
    pub starts_inside: bool,
    /// The last point is inside.
    pub ends_inside: bool,
    /// Distance along the route between the part inside and the nearer end of the route, in
    /// nautical miles. `None` when all of the route is outside.
    pub nm_from_end: Option<f64>,
}

/// Whether the zone contains `point`.
#[must_use]
pub fn frz_contains((lat, lon): LatLon) -> bool {
    point_in_polygons(frz_polygons(), lat, lon)
}

/// Follows `route` from point to point and finds the parts inside the zone.
#[must_use]
pub fn frz_contact(route: &[LatLon]) -> FrzContact {
    let edges: Vec<Arc> = zone_edges().collect();
    let mut inside_at = Vec::new();
    let mut flown = 0.0;
    for (index, point) in route.iter().enumerate() {
        if frz_contains(*point) {
            inside_at.push(flown);
        }
        let Some(leg) = route
            .get(index.wrapping_add(1))
            .map(|next| Arc::between(*point, *next))
        else {
            continue;
        };
        inside_at.extend(
            edges
                .iter()
                .filter_map(|edge| leg.crossing(edge))
                .map(|at| flown + at),
        );
        flown += leg.length();
    }
    FrzContact {
        starts_inside: route.first().is_some_and(|point| frz_contains(*point)),
        ends_inside: route.last().is_some_and(|point| frz_contains(*point)),
        nm_from_end: inside_at
            .into_iter()
            .map(|at| at.min(flown - at).max(0.0))
            .reduce(f64::min)
            .map(nautical_miles),
    }
}

/// Distance between the zone and the nearest part of `route`, in nautical miles. `None` for a route
/// without points.
#[must_use]
pub fn nm_to_frz(route: &[LatLon]) -> Option<f64> {
    if frz_contact(route).nm_from_end.is_some() {
        return Some(0.0);
    }
    let corners: Vec<DVec3> = zone_edges().map(|edge| edge.from).collect();
    let legs = route
        .iter()
        .zip(route.iter().skip(1).chain(route.last()))
        .map(|(from, to)| Arc::between(*from, *to));
    legs.flat_map(|leg| {
        corners
            .iter()
            .map(move |corner| leg.angle_to(*corner))
            .collect::<Vec<_>>()
    })
    .reduce(f64::min)
    .map(nautical_miles)
}

fn nautical_miles(angle_rad: f64) -> f64 {
    angle_rad * EARTH_MEAN_RADIUS_M / METRES_PER_NM
}

fn zone_edges() -> impl Iterator<Item = Arc> {
    frz_polygons().iter().flat_map(|polygon| {
        let ring = &polygon.exterior;
        ring.iter()
            .zip(ring.iter().skip(1).chain(ring.first()))
            .map(|(from, to)| Arc::between(position(from), position(to)))
    })
}

fn position(point: &GeodeticPosition) -> LatLon {
    (point.latitude_deg, point.longitude_deg)
}

fn unit_vector((lat, lon): LatLon) -> DVec3 {
    let (sin_lat, cos_lat) = lat.to_radians().sin_cos();
    let (sin_lon, cos_lon) = lon.to_radians().sin_cos();
    DVec3::new(cos_lat * cos_lon, cos_lat * sin_lon, sin_lat)
}

/// The shorter great circle between two points, as unit vectors from the centre of the Earth.
#[derive(Clone, Copy)]
struct Arc {
    from: DVec3,
    to: DVec3,
    /// Normal of the plane of the circle, not normalized. Zero for an arc without length.
    normal: DVec3,
}

impl Arc {
    fn between(from: LatLon, to: LatLon) -> Self {
        let (from, to) = (unit_vector(from), unit_vector(to));
        Self {
            from,
            to,
            normal: from.cross(to),
        }
    }

    fn length(&self) -> f64 {
        angle(self.from, self.to)
    }

    /// Whether `point`, which lies on the circle, is between the ends.
    fn spans(&self, point: DVec3) -> bool {
        self.normal.dot(self.from.cross(point)) >= 0.0
            && self.normal.dot(point.cross(self.to)) >= 0.0
    }

    /// Angle from the start of this arc to the place where it crosses `other`.
    fn crossing(&self, other: &Self) -> Option<f64> {
        let line = self.normal.cross(other.normal).try_normalize()?;
        [line, -line]
            .into_iter()
            .find(|point| self.spans(*point) && other.spans(*point))
            .map(|point| angle(self.from, point))
    }

    /// Angle between `point` and the nearest part of the arc.
    fn angle_to(&self, point: DVec3) -> f64 {
        let nearest_on_circle = self.normal.try_normalize().and_then(|normal| {
            (point - normal * point.dot(normal))
                .try_normalize()
                .filter(|foot| self.spans(*foot))
        });
        nearest_on_circle.map_or_else(
            || angle(point, self.from).min(angle(point, self.to)),
            |foot| angle(point, foot),
        )
    }
}

fn angle(a: DVec3, b: DVec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}
