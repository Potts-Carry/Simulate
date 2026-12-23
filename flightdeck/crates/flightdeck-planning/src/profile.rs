//! The air along the flown path, sampled for the vertical profile.

use flightdeck_map::flight_plan::approx_magnetic_variation_deg;
use serde::{Deserialize, Serialize};

use crate::aloft::{AloftSeries, SampleAltitude};
use crate::navlog::TrackPoint;

/// Columns of wind samples across the profile. More would overlap on a phone-width chart.
const COLUMNS: usize = 9;
/// Rows of wind samples up the profile.
const ROWS: usize = 7;
const FREEZING_SAMPLES: usize = 24;

/// One wind and temperature sample.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileAirSample {
    /// Distance from departure in nautical miles.
    pub distance_nm: f64,
    /// Altitude in feet.
    pub altitude_ft: f64,
    /// Direction the wind blows from in degrees true.
    pub from_true_deg: f64,
    /// Direction the wind blows from in degrees magnetic.
    pub from_magnetic_deg: f64,
    /// Wind speed in knots.
    pub speed_kt: f64,
    /// Headwind on the route in knots, negative for a tailwind.
    pub headwind_kt: f64,
    /// Outside air temperature in degrees Celsius.
    pub temperature_c: f64,
    /// Relative humidity in percent.
    pub relative_humidity_pct: Option<f64>,
}

/// A point of a line on the profile.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilePoint {
    /// Distance from departure in nautical miles.
    pub distance_nm: f64,
    /// Altitude in feet MSL.
    pub altitude_ft: f64,
}

/// Terrain along the route.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerrainSample {
    /// Distance from departure in nautical miles.
    pub distance_nm: f64,
    /// Highest elevation under the path in feet MSL.
    pub elevation_ft: f64,
    /// Highest elevation anywhere in the corridor in feet MSL.
    pub corridor_ft: f64,
}

impl TerrainSample {
    /// The elevation meant by `under`.
    #[must_use]
    pub const fn under(&self, under: GroundUnder) -> f64 {
        match under {
            GroundUnder::Path => self.elevation_ft,
            GroundUnder::Corridor => self.corridor_ft,
        }
    }
}

/// Which ground is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundUnder {
    /// Under the path.
    Path,
    /// The highest anywhere in the corridor.
    Corridor,
}

/// Where the path comes closest to the ground.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerrainClearance {
    /// Height of the path over the ground in feet, negative inside it.
    pub clearance_ft: f64,
    /// Elevation of the ground there in feet MSL.
    pub elevation_ft: f64,
    /// Distance from departure in nautical miles.
    pub distance_nm: f64,
}

/// The least height over the ground between the climb-out and the approach, absent when no terrain
/// is loaded there.
#[must_use]
pub fn least_clearance(
    track: &[TrackPoint],
    terrain: &[TerrainSample],
    under: GroundUnder,
) -> Option<TerrainClearance> {
    let total = track.last()?.distance_nm;
    // The climb-out and the approach are flown by procedure or by eye, not by cruise clearance.
    let ends = (total * 0.2).min(5.0);
    terrain
        .iter()
        .filter(|sample| sample.distance_nm >= ends && sample.distance_nm <= total - ends)
        .filter_map(|sample| {
            let elevation_ft = sample.under(under);
            Some(TerrainClearance {
                clearance_ft: altitude_at(track, sample.distance_nm)? - elevation_ft,
                elevation_ft,
                distance_nm: sample.distance_nm,
            })
        })
        .min_by(|a, b| a.clearance_ft.total_cmp(&b.clearance_ft))
}

/// Altitude of the path at a distance from departure.
pub(crate) fn altitude_at(track: &[TrackPoint], distance_nm: f64) -> Option<f64> {
    let after = track.partition_point(|point| point.distance_nm < distance_nm);
    let upper = track.get(after).or(track.last())?;
    let Some(lower) = after.checked_sub(1).and_then(|index| track.get(index)) else {
        return Some(upper.altitude_ft);
    };
    let span = upper.distance_nm - lower.distance_nm;
    let t = if span > 0.0 {
        ((distance_nm - lower.distance_nm) / span).clamp(0.0, 1.0)
    } else {
        1.0
    };
    Some(lower.altitude_ft + (upper.altitude_ft - lower.altitude_ft) * t)
}

/// Winds in a grid under `top_ft`, each at the time the flight passes it.
#[must_use]
pub fn wind_grid(track: &[TrackPoint], winds: &AloftSeries, top_ft: f64) -> Vec<ProfileAirSample> {
    let step_ft = row_spacing_ft(top_ft);
    evenly(track, COLUMNS)
        .flat_map(|point| {
            (1..=ROWS).filter_map(move |row| sample(point, winds, row as f64 * step_ft, top_ft))
        })
        .collect()
}

/// Freezing level along the route.
#[must_use]
pub fn freezing_level(track: &[TrackPoint], winds: &AloftSeries) -> Vec<ProfilePoint> {
    evenly(track, FREEZING_SAMPLES)
        .filter_map(|point| {
            Some(ProfilePoint {
                distance_nm: point.distance_nm,
                altitude_ft: winds.freezing_level_ft(
                    point.latitude_deg,
                    point.longitude_deg,
                    point.at_unix,
                )?,
            })
        })
        .collect()
}

fn sample(
    point: &TrackPoint,
    winds: &AloftSeries,
    altitude_ft: f64,
    top_ft: f64,
) -> Option<ProfileAirSample> {
    if altitude_ft > top_ft {
        return None;
    }
    let air = winds.sample(
        point.latitude_deg,
        point.longitude_deg,
        SampleAltitude::as_flown(altitude_ft),
        point.at_unix,
    )?;
    let from_true_deg = air.from_true_deg();
    let variation = approx_magnetic_variation_deg(point.latitude_deg, point.longitude_deg);
    Some(ProfileAirSample {
        distance_nm: point.distance_nm,
        altitude_ft,
        from_true_deg,
        from_magnetic_deg: (from_true_deg - variation).rem_euclid(360.0),
        speed_kt: air.speed_kt(),
        headwind_kt: air.speed_kt() * (from_true_deg - point.course_true_deg).to_radians().cos(),
        temperature_c: air.temperature_c,
        relative_humidity_pct: air.relative_humidity_pct,
    })
}

/// Rows fall on whole thousands so they can be read against the altitude axis.
fn row_spacing_ft(top_ft: f64) -> f64 {
    (top_ft / ROWS as f64 / 1_000.0).ceil().max(1.0) * 1_000.0
}

/// Up to `count` points spread evenly over the route, inset by half a gap at both ends.
fn evenly(track: &[TrackPoint], count: usize) -> impl Iterator<Item = &TrackPoint> {
    let total = track.last().map_or(0.0, |point| point.distance_nm);
    let gap = total / count as f64;
    (0..count)
        .filter_map(move |index| {
            let target = (index as f64 + 0.5) * gap;
            let at = track.partition_point(|point| point.distance_nm < target);
            track.get(at.min(track.len().checked_sub(1)?))
        })
        .scan(f64::NEG_INFINITY, |last, point| {
            let fresh = point.distance_nm > *last;
            *last = last.max(point.distance_nm);
            Some(fresh.then_some(point))
        })
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aloft::AloftForecast;
    use crate::navlog::FlightPhase;

    fn track() -> Vec<TrackPoint> {
        (0..=30)
            .map(|nm| TrackPoint {
                distance_nm: f64::from(nm),
                latitude_deg: 40.69,
                longitude_deg: -74.17 - f64::from(nm) * 0.022,
                altitude_ft: 4_500.0,
                course_true_deg: 270.0,
                at_unix: 1_797_984_000 + 12 * 3_600,
                phase: FlightPhase::Cruise,
            })
            .collect()
    }

    fn winds() -> AloftSeries {
        let bytes = include_bytes!("../fixtures/gfs_0p25_2026122300_f012_nyc.grib2");
        let mut series = AloftSeries::default();
        series.insert(AloftForecast::from_grib2(bytes).unwrap());
        series
    }

    #[test]
    fn samples_sit_on_whole_thousands_inside_the_chart() {
        let grid = wind_grid(&track(), &winds(), 9_000.0);
        assert!(grid.len() >= 30, "{}", grid.len());
        for sample in &grid {
            assert_eq!(sample.altitude_ft % 1_000.0, 0.0);
            assert!(sample.altitude_ft <= 9_000.0);
            assert!((0.0..=30.0).contains(&sample.distance_nm));
        }
    }

    #[test]
    fn a_southwest_wind_is_a_headwind_westbound() {
        let grid = wind_grid(&track(), &winds(), 9_000.0);
        let aloft = grid.iter().find(|s| s.altitude_ft >= 6_000.0).unwrap();
        assert!(aloft.headwind_kt > 0.0, "{aloft:?}");
        assert!(aloft.headwind_kt <= aloft.speed_kt);
    }

    #[test]
    fn the_freezing_level_runs_along_the_route() {
        let line = freezing_level(&track(), &winds());
        assert_eq!(line.len(), FREEZING_SAMPLES);
        assert!(line.windows(2).all(|w| w[1].distance_nm > w[0].distance_nm));
        assert!(
            line.iter()
                .all(|p| (7_000.0..12_000.0).contains(&p.altitude_ft))
        );
    }

    #[test]
    fn without_a_forecast_or_a_route_there_is_nothing_to_draw() {
        assert!(wind_grid(&track(), &AloftSeries::default(), 9_000.0).is_empty());
        assert!(wind_grid(&[], &winds(), 9_000.0).is_empty());
        assert!(freezing_level(&[], &winds()).is_empty());
    }
}
