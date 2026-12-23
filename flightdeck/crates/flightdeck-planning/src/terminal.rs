//! Observed and forecast conditions at an airport, read at the time the flight is there.

use airmass_core::{Ceiling, FlightCategory, StatuteMiles};
use serde::{Deserialize, Serialize};

use crate::error::TerminalError;

mod wire;

#[cfg(test)]
mod tests;

/// Latest observation at a station.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StationObservation {
    /// ICAO identifier.
    pub station: String,
    /// Latitude in degrees.
    pub latitude_deg: f64,
    /// Longitude in degrees.
    pub longitude_deg: f64,
    /// Observation time in Unix seconds.
    pub observed_unix: i64,
    /// Report text as issued.
    pub raw: String,
    /// Conditions in the report.
    pub conditions: Conditions,
    /// Temperature in degrees Celsius.
    pub temperature_c: Option<f64>,
    /// Dew point in degrees Celsius.
    pub dewpoint_c: Option<f64>,
    /// Altimeter setting in inches of mercury.
    pub altimeter_in_hg: Option<f64>,
}

/// Terminal forecast for a station.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StationForecast {
    /// ICAO identifier.
    pub station: String,
    /// Latitude in degrees.
    pub latitude_deg: f64,
    /// Longitude in degrees.
    pub longitude_deg: f64,
    /// Issue time in Unix seconds.
    pub issued_unix: Option<i64>,
    /// Start of validity in Unix seconds.
    pub valid_from_unix: i64,
    /// End of validity in Unix seconds.
    pub valid_to_unix: i64,
    /// Forecast text as issued.
    pub raw: String,
    /// Periods in issue order.
    pub periods: Vec<ForecastPeriod>,
}

/// How a forecast period applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PeriodKind {
    /// Conditions expected throughout.
    Prevailing,
    /// Conditions changing gradually to a new prevailing state.
    Becoming,
    /// Temporary fluctuations.
    Temporary,
    /// Conditions with a stated probability.
    Probable,
}

/// One change group of a terminal forecast.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForecastPeriod {
    /// How the period applies.
    pub kind: PeriodKind,
    /// Start in Unix seconds.
    pub from_unix: i64,
    /// End in Unix seconds.
    pub to_unix: i64,
    /// When a gradual change is complete, in Unix seconds.
    pub complete_unix: Option<i64>,
    /// Probability in percent, when stated.
    pub probability_pct: Option<u8>,
    /// Conditions named by the group.
    pub conditions: Conditions,
}

/// Wind, visibility, weather and ceiling. An absent value was not reported.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conditions {
    /// Direction the wind blows from in degrees true, absent when variable.
    pub wind_from_deg: Option<f64>,
    /// Wind speed in knots.
    pub wind_kt: Option<f64>,
    /// Gust in knots.
    pub gust_kt: Option<f64>,
    /// Visibility in statute miles.
    pub visibility_sm: Option<f64>,
    /// True when the visibility is a lower bound, as in `P6SM`.
    pub visibility_or_more: bool,
    /// Lowest broken, overcast or obscured layer in feet above the airport.
    pub ceiling_ft: Option<u32>,
    /// True when the report establishes the sky condition.
    pub sky_reported: bool,
    /// Weather groups as reported, such as `-RA BR`.
    pub weather: Option<String>,
}

/// Forecast conditions at one moment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedConditions {
    /// Conditions expected to prevail.
    pub prevailing: Conditions,
    /// Category of the prevailing conditions, absent when the forecast does not establish it.
    pub category: Option<FlightCategory>,
    /// Temporary, probable and still-changing groups that overlap the moment.
    pub variations: Vec<Variation>,
    /// Lowest category among the prevailing conditions and every variation.
    pub worst_category: Option<FlightCategory>,
}

/// A temporary or probable departure from the prevailing conditions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Variation {
    /// How the group applies.
    pub kind: PeriodKind,
    /// Probability in percent, when stated.
    pub probability_pct: Option<u8>,
    /// Prevailing conditions with the group's changes applied.
    pub conditions: Conditions,
    /// Category of those conditions.
    pub category: Option<FlightCategory>,
}

/// Reads the station observations in an AWC METAR response.
///
/// Records without a station, position or time are skipped, because nothing can be placed or aged
/// from them.
///
/// # Errors
///
/// Returns [`TerminalError`] when the bytes are not the expected JSON.
pub fn parse_observations(bytes: &[u8]) -> Result<Vec<StationObservation>, TerminalError> {
    wire::observations(bytes)
}

/// Reads the terminal forecasts in an AWC TAF response.
///
/// # Errors
///
/// Returns [`TerminalError`] when the bytes are not the expected JSON.
pub fn parse_forecasts(bytes: &[u8]) -> Result<Vec<StationForecast>, TerminalError> {
    wire::forecasts(bytes)
}

impl Conditions {
    /// Flight category, or `None` when visibility or sky condition is not reported.
    #[must_use]
    pub fn category(&self) -> Option<FlightCategory> {
        let visibility = self.visibility_sm?;
        if !self.sky_reported || !visibility.is_finite() || visibility < 0.0 {
            return None;
        }
        // Reported visibilities are multiples of 1/16 mile, so this is exact.
        let sixteenths = (visibility * 16.0).round().min(f64::from(u32::MAX)) as u32;
        let ceiling = self.ceiling_ft.map_or(Ceiling::NoCeiling, Ceiling::Height);
        StatuteMiles::new(sixteenths, 16)
            .map(|miles| FlightCategory::from_conditions(ceiling, miles))
    }

    /// Replaces what a change group names and keeps the rest.
    fn changed_by(&self, change: &Self) -> Self {
        let mut merged = self.clone();
        if change.wind_kt.is_some() {
            merged.wind_from_deg = change.wind_from_deg;
            merged.wind_kt = change.wind_kt;
            merged.gust_kt = change.gust_kt;
        }
        if change.visibility_sm.is_some() {
            merged.visibility_sm = change.visibility_sm;
            merged.visibility_or_more = change.visibility_or_more;
        }
        if change.sky_reported {
            merged.sky_reported = true;
            merged.ceiling_ft = change.ceiling_ft;
        }
        if change.weather.is_some() {
            merged.weather.clone_from(&change.weather);
        }
        merged
    }
}

impl StationForecast {
    /// Conditions expected at `at_unix`, or `None` outside the forecast's validity.
    #[must_use]
    pub fn at(&self, at_unix: i64) -> Option<ExpectedConditions> {
        if at_unix < self.valid_from_unix || at_unix >= self.valid_to_unix {
            return None;
        }
        let mut prevailing: Option<Conditions> = None;
        let mut changing = Vec::new();
        for period in self.periods.iter().filter(|p| p.from_unix <= at_unix) {
            match period.kind {
                PeriodKind::Prevailing => prevailing = Some(period.conditions.clone()),
                PeriodKind::Becoming => {
                    if period.complete_unix.unwrap_or(period.from_unix) <= at_unix {
                        let base = prevailing.unwrap_or_default();
                        prevailing = Some(base.changed_by(&period.conditions));
                    } else {
                        changing.push(period);
                    }
                }
                PeriodKind::Temporary | PeriodKind::Probable => {
                    if at_unix < period.to_unix {
                        changing.push(period);
                    }
                }
            }
        }
        let prevailing = prevailing?;
        let variations: Vec<Variation> = changing
            .into_iter()
            .map(|period| {
                let conditions = prevailing.changed_by(&period.conditions);
                Variation {
                    kind: period.kind,
                    probability_pct: period.probability_pct,
                    category: conditions.category(),
                    conditions,
                }
            })
            .collect();
        let category = prevailing.category();
        let worst_category = variations
            .iter()
            .filter_map(|variation| variation.category)
            .chain(category)
            .max();
        Some(ExpectedConditions {
            prevailing,
            category,
            variations,
            worst_category,
        })
    }
}
