//! Bounded inverse solution on the reference ellipsoid.

use crate::{Geodetic, WGS84_A, WGS84_B, WGS84_F};
use libm::{atan2, cos, hypot, sin, sincos};

/// Surface distance and forward azimuths along a WGS-84 geodesic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InverseGeodesic {
    /// Ellipsoidal surface distance in metres.
    pub distance_m: f64,
    /// True course leaving the first point, in degrees clockwise from north.
    pub initial_deg: f64,
    /// True course arriving at the second point, in degrees clockwise from north.
    pub final_deg: f64,
}

/// Solves the WGS-84 inverse problem ignoring height. Coincident, near-antipodal,
/// invalid or non-converging inputs have no reliable course and return `None`.
#[must_use]
pub fn wgs84_inverse(start: Geodetic, end: Geodetic) -> Option<InverseGeodesic> {
    for p in [start, end] {
        if !(p.lat_rad.abs() <= core::f64::consts::FRAC_PI_2
            && p.lon_rad.abs() <= core::f64::consts::PI)
        {
            return None;
        }
    }
    // Reduced latitudes and auxiliary-sphere longitude (ellipsoidal inverse iteration).
    let reduced = |lat| sincos(atan2((1. - WGS84_F) * sin(lat), cos(lat)));
    let (s1, c1) = reduced(start.lat_rad);
    let (s2, c2) = reduced(end.lat_rad);
    let delta = end.lon_rad - start.lon_rad;
    let longitude = atan2(sin(delta), cos(delta));
    let mut lambda = longitude;
    for _ in 0..32 {
        let (sl, cl) = sincos(lambda);
        let east = c2 * sl;
        let north = c1 * s2 - s1 * c2 * cl;
        let ss = hypot(east, north);
        let cs = s1 * s2 + c1 * c2 * cl;
        if ss < 1e-14 || cs < -0.9999 {
            return None;
        }
        let sigma = atan2(ss, cs);
        let sin_alpha = c1 * east / ss;
        let cos_sq = (1. - sin_alpha * sin_alpha).max(0.);
        let mid = if cos_sq < 1e-15 {
            0.
        } else {
            cs - 2. * s1 * s2 / cos_sq
        };
        let c = WGS84_F / 16. * cos_sq * (4. + WGS84_F * (4. - 3. * cos_sq));
        let next = longitude
            + (1. - c)
                * WGS84_F
                * sin_alpha
                * (sigma + c * ss * (mid + c * cs * (2. * mid * mid - 1.)));
        if (next - lambda).abs() <= 1e-13 {
            return Some(InverseGeodesic {
                distance_m: distance(cos_sq, sigma, ss, cs, mid),
                initial_deg: atan2(east, north).to_degrees().rem_euclid(360.),
                final_deg: atan2(c1 * sl, c1 * s2 * cl - s1 * c2)
                    .to_degrees()
                    .rem_euclid(360.),
            });
        }
        lambda = next;
    }
    None
}

fn distance(cos_sq: f64, sigma: f64, ss: f64, cs: f64, mid: f64) -> f64 {
    let ratio = WGS84_A / WGS84_B;
    let u = cos_sq * (ratio * ratio - 1.);
    let a = 1. + u / 16384. * (4096. + u * (-768. + u * (320. - 175. * u)));
    let b = u / 1024. * (256. + u * (-128. + u * (74. - 47. * u)));
    let correction =
        cs * (2. * mid * mid - 1.) - b / 6. * mid * (4. * ss * ss - 3.) * (4. * mid * mid - 3.);
    WGS84_B * a * (sigma - b * ss * (mid + b / 4. * correction))
}
