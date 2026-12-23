//! Wind, temperature, humidity and freezing level from gridded model forecasts.
//!
//! `world_aloft` answers with still standard air where it holds no sounding. That is the right
//! default for flying a vehicle through a simulated sky and the wrong one for planning fuel, so
//! this model answers `None` instead and the nav log says which legs have no wind.

mod forecast;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use forecast::AloftForecast;

/// Longest gap between two forecasts that is still interpolated.
const MAX_BRACKET_GAP_S: i64 = 6 * 3_600;
/// How far outside its valid time a single forecast still answers.
const EDGE_TOLERANCE_S: i64 = 90 * 60;
/// Forecast hours held at once.
const MAX_FORECASTS: usize = 16;
/// US transition altitude; above it aircraft fly pressure altitudes.
const TRANSITION_ALTITUDE_FT: f64 = 18_000.0;

/// Altitude to sample at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SampleAltitude {
    /// Feet above mean sea level.
    Msl(f64),
    /// Pressure altitude in feet (flight level × 100).
    Pressure(f64),
}

impl SampleAltitude {
    /// The reference a US flight uses at `altitude_ft`: MSL below 18,000 ft, pressure above.
    #[must_use]
    pub fn as_flown(altitude_ft: f64) -> Self {
        if altitude_ft >= TRANSITION_ALTITUDE_FT {
            Self::Pressure(altitude_ft)
        } else {
            Self::Msl(altitude_ft)
        }
    }
}

/// The air at one point, altitude and time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AloftPoint {
    /// Eastward wind component in knots.
    pub east_kt: f64,
    /// Northward wind component in knots.
    pub north_kt: f64,
    /// Outside air temperature in degrees Celsius.
    pub temperature_c: f64,
    /// Relative humidity in percent, when the forecast carries it.
    pub relative_humidity_pct: Option<f64>,
}

impl AloftPoint {
    /// Wind speed in knots.
    #[must_use]
    pub fn speed_kt(&self) -> f64 {
        self.east_kt.hypot(self.north_kt)
    }

    /// Direction the wind blows from, degrees true in `(0, 360]`.
    #[must_use]
    pub fn from_true_deg(&self) -> f64 {
        let degrees = (-self.east_kt)
            .atan2(-self.north_kt)
            .to_degrees()
            .rem_euclid(360.0);
        if degrees == 0.0 { 360.0 } else { degrees }
    }

    pub(crate) fn blend(a: Self, b: Self, t: f64) -> Self {
        let mix = |x: f64, y: f64| x + (y - x) * t;
        Self {
            east_kt: mix(a.east_kt, b.east_kt),
            north_kt: mix(a.north_kt, b.north_kt),
            temperature_c: mix(a.temperature_c, b.temperature_c),
            relative_humidity_pct: a
                .relative_humidity_pct
                .zip(b.relative_humidity_pct)
                .map(|(x, y)| mix(x, y)),
        }
    }
}

/// Identity and age of the forecast behind an answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AloftProvenance {
    /// Model name as shown to the pilot.
    pub model: String,
    /// Model cycle in Unix seconds.
    pub cycle_unix: i64,
    /// First forecast valid time held.
    pub first_valid_unix: i64,
    /// Last forecast valid time held.
    pub last_valid_unix: i64,
}

/// Forecasts for consecutive valid times.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AloftSeries {
    forecasts: Vec<AloftForecast>,
}

impl AloftSeries {
    /// Adds a forecast. For the same valid time the newer model cycle wins.
    pub fn insert(&mut self, forecast: AloftForecast) {
        if let Some(held) = self
            .forecasts
            .iter_mut()
            .find(|held| held.valid_unix() == forecast.valid_unix())
        {
            // A forecast for another area replaces the held one: the route moved.
            if forecast.cycle_unix() >= held.cycle_unix() || !held.same_grid(&forecast) {
                *held = forecast;
            }
            return;
        }
        self.forecasts.push(forecast);
        self.forecasts.sort_by_key(AloftForecast::valid_unix);
        if self.forecasts.len() > MAX_FORECASTS {
            self.forecasts.remove(0);
        }
    }

    /// Drops every forecast.
    pub fn clear(&mut self) {
        self.forecasts.clear();
    }

    /// True when no forecast is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.forecasts.is_empty()
    }

    /// Cycle and valid times held, for display next to anything derived from them.
    #[must_use]
    pub fn provenance(&self) -> Option<AloftProvenance> {
        let first = self.forecasts.first()?;
        let last = self.forecasts.last()?;
        Some(AloftProvenance {
            model: "GFS 0.25°".to_owned(),
            cycle_unix: self
                .forecasts
                .iter()
                .map(AloftForecast::cycle_unix)
                .min()
                .unwrap_or_else(|| first.cycle_unix()),
            first_valid_unix: first.valid_unix(),
            last_valid_unix: last.valid_unix(),
        })
    }

    /// The air at a point, or `None` outside the forecast's area, altitude range or time.
    #[must_use]
    pub fn sample(
        &self,
        lat_deg: f64,
        lon_deg: f64,
        altitude: SampleAltitude,
        at_unix: i64,
    ) -> Option<AloftPoint> {
        self.at_time(at_unix, |forecast| {
            forecast.sample(lat_deg, lon_deg, altitude)
        })
        .and_then(|(a, b, t)| Some(AloftPoint::blend(a?, b?, t)))
    }

    /// Height of the 0 °C isotherm in feet MSL.
    #[must_use]
    pub fn freezing_level_ft(&self, lat_deg: f64, lon_deg: f64, at_unix: i64) -> Option<f64> {
        self.at_time(at_unix, |forecast| {
            forecast.freezing_level_ft(lat_deg, lon_deg)
        })
        .and_then(|(a, b, t)| a.zip(b).map(|(x, y)| x + (y - x) * t))
    }

    fn at_time<T: Copy>(
        &self,
        at_unix: i64,
        read: impl Fn(&AloftForecast) -> Option<T>,
    ) -> Option<(Option<T>, Option<T>, f64)> {
        let before = self
            .forecasts
            .iter()
            .rev()
            .find(|f| f.valid_unix() <= at_unix);
        let after = self.forecasts.iter().find(|f| f.valid_unix() >= at_unix);
        match (before, after) {
            (Some(a), Some(b)) => {
                let gap = b.valid_unix() - a.valid_unix();
                if gap > MAX_BRACKET_GAP_S {
                    return None;
                }
                let t = if gap == 0 {
                    0.0
                } else {
                    (at_unix - a.valid_unix()) as f64 / gap as f64
                };
                Some((read(a), read(b), t))
            }
            (Some(only), None) | (None, Some(only)) => {
                if (at_unix - only.valid_unix()).abs() > EDGE_TOLERANCE_S {
                    return None;
                }
                let value = read(only);
                Some((value, value, 0.0))
            }
            (None, None) => None,
        }
    }
}
