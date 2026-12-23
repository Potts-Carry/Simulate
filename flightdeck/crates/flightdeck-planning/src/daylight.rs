//! Sunrise, sunset and civil twilight.
//!
//! 14 CFR 1.1 defines night by civil twilight, and 14 CFR 91.151 sets the VFR reserve by it.

use serde::{Deserialize, Serialize};

/// Geometric elevation of the sun's centre at sunrise and sunset: refraction and semidiameter.
const HORIZON_ELEVATION_DEG: f64 = -0.833;
/// Elevation that bounds civil twilight.
const CIVIL_ELEVATION_DEG: f64 = -6.0;
const DAY_S: i64 = 86_400;

/// Sun events of one solar day. Absent where the sun does not cross the elevation that day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Daylight {
    /// Start of morning civil twilight in Unix seconds.
    pub civil_dawn_unix: Option<i64>,
    /// Sunrise in Unix seconds.
    pub sunrise_unix: Option<i64>,
    /// Sunset in Unix seconds.
    pub sunset_unix: Option<i64>,
    /// End of evening civil twilight in Unix seconds.
    pub civil_dusk_unix: Option<i64>,
    /// True when the queried moment is night under 14 CFR 1.1.
    pub is_night: bool,
}

impl Daylight {
    /// Events of the solar day containing `at_unix`, and whether that moment is night.
    #[must_use]
    pub fn at(lat_deg: f64, lon_deg: f64, at_unix: i64) -> Self {
        let noon = solar_noon_near(lon_deg, at_unix);
        let cross = |from: i64, to: i64, elevation: f64| {
            find_crossing(lat_deg, lon_deg, from, to, elevation)
        };
        let (start, end) = (noon - DAY_S / 2, noon + DAY_S / 2);
        Self {
            civil_dawn_unix: cross(start, noon, CIVIL_ELEVATION_DEG),
            sunrise_unix: cross(start, noon, HORIZON_ELEVATION_DEG),
            sunset_unix: cross(noon, end, HORIZON_ELEVATION_DEG),
            civil_dusk_unix: cross(noon, end, CIVIL_ELEVATION_DEG),
            is_night: sun_elevation_deg(lat_deg, lon_deg, at_unix) < CIVIL_ELEVATION_DEG,
        }
    }
}

/// Geometric elevation of the sun's centre in degrees, good to about 0.02°.
#[must_use]
pub fn sun_elevation_deg(lat_deg: f64, lon_deg: f64, at_unix: i64) -> f64 {
    let (declination, equation_of_time_min) = solar_position(at_unix);
    let minutes = at_unix.rem_euclid(DAY_S) as f64 / 60.0;
    let hour_angle = ((minutes + equation_of_time_min + 4.0 * lon_deg) / 4.0 - 180.0).to_radians();
    let latitude = lat_deg.to_radians();
    (latitude.sin() * declination.sin() + latitude.cos() * declination.cos() * hour_angle.cos())
        .clamp(-1.0, 1.0)
        .asin()
        .to_degrees()
}

/// Declination in radians and equation of time in minutes (Meeus, low precision).
fn solar_position(at_unix: i64) -> (f64, f64) {
    let centuries = (at_unix as f64 / DAY_S as f64 + 2_440_587.5 - 2_451_545.0) / 36_525.0;
    let mean_longitude = (280.466_46 + 36_000.769_83 * centuries).rem_euclid(360.0);
    let anomaly = (357.529_11 + 35_999.050_29 * centuries).to_radians();
    let center = (1.914_602 - 0.004_817 * centuries) * anomaly.sin()
        + 0.019_993 * (2.0 * anomaly).sin()
        + 0.000_289 * (3.0 * anomaly).sin();
    let node = (125.04 - 1_934.136 * centuries).to_radians();
    let apparent = (mean_longitude + center - 0.005_69 - 0.004_78 * node.sin()).to_radians();
    let obliquity = (23.439_291 - 0.013_004_2 * centuries + 0.002_56 * node.cos()).to_radians();
    let declination = (obliquity.sin() * apparent.sin()).clamp(-1.0, 1.0).asin();
    let right_ascension = (obliquity.cos() * apparent.sin())
        .atan2(apparent.cos())
        .to_degrees();
    let mut difference = (mean_longitude - 0.005_718_3 - right_ascension).rem_euclid(360.0);
    if difference > 180.0 {
        difference -= 360.0;
    }
    (declination, difference * 4.0)
}

fn solar_noon_near(lon_deg: f64, at_unix: i64) -> i64 {
    let (_, equation_of_time_min) = solar_position(at_unix);
    let noon_of_day = ((720.0 - 4.0 * lon_deg - equation_of_time_min) * 60.0).round() as i64;
    let first = at_unix.div_euclid(DAY_S) * DAY_S + noon_of_day;
    let days = (at_unix - first + DAY_S / 2).div_euclid(DAY_S);
    first + days * DAY_S
}

/// Between midnight and noon the elevation is monotonic, so a sign change brackets one root.
fn find_crossing(lat_deg: f64, lon_deg: f64, from: i64, to: i64, elevation: f64) -> Option<i64> {
    let above = |at: i64| sun_elevation_deg(lat_deg, lon_deg, at) > elevation;
    let start_above = above(from);
    if start_above == above(to) {
        return None;
    }
    let (mut low, mut high) = (from, to);
    while high - low > 1 {
        let mid = low + (high - low) / 2;
        if above(mid) == start_above {
            low = mid;
        } else {
            high = mid;
        }
    }
    Some(high)
}

#[cfg(test)]
mod tests;
