//! Where the beam goes and how strongly it looks there.

use core::f64::consts::LN_2;

use glam::DVec3;
use sim_geo::{Geodetic, LocalFrame, WGS84_A, WGS84_E2};
use world_propagation::p526::DEFAULT_EFFECTIVE_EARTH_RADIUS_M;

#[cfg(test)]
mod tests;

/// Slices the beam's height is cut into. In a beam 4 degrees tall they stand
/// 900 m apart at 200 km, finer than the rain is deep.
const SLICES: u32 = 41;
/// Reach of the outermost slice from the beam axis, in beamwidths. The
/// two-way pattern is 37 dB down there.
const SLICE_REACH: f64 = 1.25;

/// Two-way antenna response relative to its peak, `off_deg` from the axis of a
/// Gaussian beam `beamwidth_deg` wide that never falls under its side lobes.
pub(crate) fn two_way_response(off_deg: f64, beamwidth_deg: f64, sidelobe: f64) -> f64 {
    let x = off_deg / beamwidth_deg;
    libm::exp(-8.0 * LN_2 * x * x).max(sidelobe * sidelobe)
}

/// One slice of the beam's height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Slice {
    /// Elevation above the horizontal, radians.
    pub(crate) elevation_rad: f64,
    /// Share of the two-way response, the slices summing to one.
    pub(crate) weight: f64,
}

/// Elevation between neighbouring slices, radians.
pub(crate) fn slice_step_rad(beamwidth_deg: f64) -> f64 {
    (2.0 * SLICE_REACH * beamwidth_deg / f64::from(SLICES - 1)).to_radians()
}

/// The beam cut into slices about `axis_deg` above the horizontal.
pub(crate) fn slices(axis_deg: f64, beamwidth_deg: f64) -> Vec<Slice> {
    let step = 2.0 * SLICE_REACH / f64::from(SLICES - 1);
    let raw: Vec<(f64, f64)> = (0..SLICES)
        .map(|i| {
            let off_deg = (f64::from(i) * step - SLICE_REACH) * beamwidth_deg;
            let weight = two_way_response(off_deg, beamwidth_deg, 0.0);
            ((axis_deg + off_deg).to_radians(), weight)
        })
        .collect();
    let total: f64 = raw.iter().map(|(_, weight)| weight).sum();
    raw.into_iter()
        .map(|(elevation_rad, weight)| Slice {
            elevation_rad,
            weight: weight / total,
        })
        .collect()
}

/// A stretch of ground seen from the antenna.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sightline {
    /// Elevation of the ground above the antenna's horizontal, radians.
    pub(crate) elevation_rad: f64,
    /// Sine of the angle between the beam and level ground there; not
    /// positive beyond the horizon.
    pub(crate) sin_grazing: f64,
}

/// Straight rays over an Earth of 4/3 its radius, which stands for the way a
/// standard atmosphere bends real ones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BentEarth {
    antenna_radius_m: f64,
}

impl BentEarth {
    pub(crate) fn from_height(antenna_height_m: f64) -> Self {
        Self {
            antenna_radius_m: DEFAULT_EFFECTIVE_EARTH_RADIUS_M + antenna_height_m,
        }
    }

    /// Height of the ray at slant range `range_m`, metres.
    pub(crate) fn height_m(&self, range_m: f64, elevation_rad: f64) -> f64 {
        let a = self.antenna_radius_m;
        let square = a * a + range_m * (range_m + 2.0 * a * libm::sin(elevation_rad));
        libm::sqrt(square.max(0.0)) - DEFAULT_EFFECTIVE_EARTH_RADIUS_M
    }

    /// Distance over the ground to the point under the ray, metres.
    pub(crate) fn ground_distance_m(&self, range_m: f64, elevation_rad: f64) -> f64 {
        let across = range_m * libm::cos(elevation_rad);
        let along = self.antenna_radius_m + range_m * libm::sin(elevation_rad);
        DEFAULT_EFFECTIVE_EARTH_RADIUS_M * libm::atan2(across, along)
    }

    /// The ground `ground_height_m` high at slant range `range_m`, or `None`
    /// where the pulse has not reached down to it.
    pub(crate) fn sight_ground(&self, range_m: f64, ground_height_m: f64) -> Option<Sightline> {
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
pub(crate) struct GroundTrack {
    up: DVec3,
    ahead: DVec3,
    radius_m: f64,
}

impl GroundTrack {
    pub(crate) fn from_bearing(origin: &Geodetic, bearing_rad: f64) -> Self {
        let frame = LocalFrame::at(origin);
        let sin_lat = libm::sin(origin.lat_rad);
        Self {
            up: frame.up(),
            ahead: frame.north() * libm::cos(bearing_rad) + frame.east() * libm::sin(bearing_rad),
            // Geometric mean of the ellipsoid's two radii of curvature.
            radius_m: WGS84_A * libm::sqrt(1.0 - WGS84_E2) / (1.0 - WGS84_E2 * sin_lat * sin_lat),
        }
    }

    /// The point `distance_m` along the track, at `height_m`.
    pub(crate) fn point(&self, distance_m: f64, height_m: f64) -> Geodetic {
        let angle = distance_m / self.radius_m;
        let up = self.up * libm::cos(angle) + self.ahead * libm::sin(angle);
        Geodetic {
            lat_rad: libm::asin(up.z.clamp(-1.0, 1.0)),
            lon_rad: libm::atan2(up.y, up.x),
            height_m,
        }
    }
}
