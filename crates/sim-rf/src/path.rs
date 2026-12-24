//! How a beam travels over the Earth.

use glam::DVec3;
use sim_geo::{Geodetic, LocalFrame, WGS84_A, WGS84_E2};
use world_propagation::p526::DEFAULT_EFFECTIVE_EARTH_RADIUS_M;

#[cfg(test)]
mod tests;

/// A stretch of ground seen from the antenna.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sightline {
    /// Elevation of the ground above the antenna's horizontal, radians.
    pub elevation_rad: f64,
    /// Sine of the angle between the beam and level ground there; not
    /// positive beyond the horizon.
    pub sin_grazing: f64,
}

/// Straight rays over an Earth of 4/3 its radius, which stands for the way a
/// standard atmosphere bends real ones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BentEarth {
    antenna_radius_m: f64,
}

impl BentEarth {
    /// The Earth under an antenna at `antenna_height_m`.
    #[must_use]
    pub fn from_height(antenna_height_m: f64) -> Self {
        Self {
            antenna_radius_m: DEFAULT_EFFECTIVE_EARTH_RADIUS_M + antenna_height_m,
        }
    }

    /// Height of the ray at slant range `range_m`, metres.
    #[must_use]
    pub fn height_m(&self, range_m: f64, elevation_rad: f64) -> f64 {
        let a = self.antenna_radius_m;
        let square = a * a + range_m * (range_m + 2.0 * a * libm::sin(elevation_rad));
        libm::sqrt(square.max(0.0)) - DEFAULT_EFFECTIVE_EARTH_RADIUS_M
    }

    /// Distance over the ground to the point under the ray, metres.
    #[must_use]
    pub fn ground_distance_m(&self, range_m: f64, elevation_rad: f64) -> f64 {
        let across = range_m * libm::cos(elevation_rad);
        let along = self.antenna_radius_m + range_m * libm::sin(elevation_rad);
        DEFAULT_EFFECTIVE_EARTH_RADIUS_M * libm::atan2(across, along)
    }

    /// The ground `ground_height_m` high at slant range `range_m`, or `None`
    /// where the pulse has not reached down to it.
    #[must_use]
    pub fn sight_ground(&self, range_m: f64, ground_height_m: f64) -> Option<Sightline> {
        let a = self.antenna_radius_m;
        let g = DEFAULT_EFFECTIVE_EARTH_RADIUS_M + ground_height_m;
        let sin_elevation = (g * g - a * a - range_m * range_m) / (2.0 * range_m * a);
        if !(-1.0..=1.0).contains(&sin_elevation) {
            return None;
        }
        Some(Sightline {
            elevation_rad: libm::asin(sin_elevation),
            sin_grazing: (a * a - range_m * range_m - g * g) / (2.0 * range_m * g),
        })
    }
}

/// A great circle leaving one point in one direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundTrack {
    up: DVec3,
    ahead: DVec3,
    radius_m: f64,
}

impl GroundTrack {
    /// The track from `origin` toward the true bearing `bearing_rad`.
    #[must_use]
    pub fn from_bearing(origin: &Geodetic, bearing_rad: f64) -> Self {
        let frame = LocalFrame::at(origin);
        let sin_lat = libm::sin(origin.lat_rad);
        Self {
            up: frame.up(),
            ahead: frame.north() * libm::cos(bearing_rad) + frame.east() * libm::sin(bearing_rad),
            // Geometric mean of the ellipsoid's two radii of curvature.
            radius_m: WGS84_A * libm::sqrt(1.0 - WGS84_E2) / (1.0 - WGS84_E2 * sin_lat * sin_lat),
        }
    }

    /// The track from `origin` through the point over `to`. It leaves northward when the two
    /// lie on one vertical.
    #[must_use]
    pub fn toward(origin: &Geodetic, to: &Geodetic) -> Self {
        let north = Self::from_bearing(origin, 0.0);
        let there = LocalFrame::at(to).up();
        let ahead = (there - north.up * there.dot(north.up)).normalize_or(north.ahead);
        Self { ahead, ..north }
    }

    /// Metres along the track to the point nearest `to`.
    #[must_use]
    pub fn distance_to(&self, to: &Geodetic) -> f64 {
        let there = LocalFrame::at(to).up();
        self.radius_m * libm::atan2(there.dot(self.ahead), there.dot(self.up))
    }

    /// The point `distance_m` along the track, at `height_m`.
    #[must_use]
    pub fn point(&self, distance_m: f64, height_m: f64) -> Geodetic {
        let angle = distance_m / self.radius_m;
        let up = self.up * libm::cos(angle) + self.ahead * libm::sin(angle);
        Geodetic {
            lat_rad: libm::asin(up.z.clamp(-1.0, 1.0)),
            lon_rad: libm::atan2(up.y, up.x),
            height_m,
        }
    }
}
