//! Great-circle offsets for chart and picker overlays.
//!
//! Points are `[longitude, latitude]` degrees, the GeoJSON order.

use great_circle::{LatLon, Sphere};

pub(crate) use great_circle::METRES_PER_NM;

/// Initial great-circle bearing from `from` to `to` (`[lon, lat]` degrees), degrees true.
pub(crate) fn initial_bearing_deg(from: [f64; 2], to: [f64; 2]) -> f64 {
    LatLon::from_lon_lat(from).initial_bearing_deg(LatLon::from_lon_lat(to))
}

/// Wraps `lon_deg` into `-180.0..=180.0`.
pub(crate) fn wrap_lon_deg(lon_deg: f64) -> f64 {
    (lon_deg + 180.0).rem_euclid(360.0) - 180.0
}

/// The point `distance_m` along the great circle leaving `from` (`[lon, lat]` degrees) at
/// `bearing_deg`, as `[lon, lat]` degrees.
pub(crate) fn destination(from: [f64; 2], bearing_deg: f64, distance_m: f64) -> [f64; 2] {
    Sphere::EARTH
        .destination(LatLon::from_lon_lat(from), bearing_deg, distance_m)
        .lon_lat()
}

#[cfg(test)]
mod tests;
