//! The AWC data API's JSON records.

use serde::Deserialize;

use super::{Conditions, ForecastPeriod, PeriodKind, StationForecast, StationObservation};
use crate::awc::{iso_to_unix, parse_list};
use crate::error::TerminalError;
use crate::plain_words::present_weather;

const HPA_PER_IN_HG: f64 = 33.863_89;

/// A number the API sometimes writes as text, such as `"10+"` or `"VRB"`.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Loose {
    Number(f64),
    Text(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metar {
    icao_id: Option<String>,
    obs_time: Option<i64>,
    lat: Option<f64>,
    lon: Option<f64>,
    raw_ob: Option<String>,
    temp: Option<f64>,
    dewp: Option<f64>,
    altim: Option<f64>,
    wx_string: Option<String>,
    vert_vis: Option<f64>,
    wdir: Option<Loose>,
    wspd: Option<f64>,
    wgst: Option<f64>,
    visib: Option<Loose>,
    clouds: Option<Vec<Cloud>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Taf {
    icao_id: Option<String>,
    lat: Option<f64>,
    lon: Option<f64>,
    issue_time: Option<String>,
    valid_time_from: Option<i64>,
    valid_time_to: Option<i64>,
    #[serde(rename = "rawTAF")]
    raw_taf: Option<String>,
    fcsts: Option<Vec<Group>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    time_from: Option<i64>,
    time_to: Option<i64>,
    time_bec: Option<i64>,
    fcst_change: Option<String>,
    probability: Option<f64>,
    wdir: Option<Loose>,
    wspd: Option<f64>,
    wgst: Option<f64>,
    visib: Option<Loose>,
    vert_vis: Option<f64>,
    wx_string: Option<String>,
    clouds: Option<Vec<Cloud>>,
}

#[derive(Deserialize)]
struct Cloud {
    cover: Option<String>,
    base: Option<f64>,
}

struct Reported {
    wdir: Option<Loose>,
    wspd: Option<f64>,
    wgst: Option<f64>,
    visib: Option<Loose>,
    vert_vis: Option<f64>,
    wx_string: Option<String>,
    clouds: Vec<Cloud>,
}

pub(super) fn observations(bytes: &[u8]) -> Result<Vec<StationObservation>, TerminalError> {
    let records: Vec<Metar> = parse_list(bytes, "METAR")?;
    Ok(records.into_iter().filter_map(observation).collect())
}

pub(super) fn forecasts(bytes: &[u8]) -> Result<Vec<StationForecast>, TerminalError> {
    let records: Vec<Taf> = parse_list(bytes, "TAF")?;
    Ok(records.into_iter().filter_map(forecast).collect())
}

fn observation(metar: Metar) -> Option<StationObservation> {
    Some(StationObservation {
        station: metar.icao_id?,
        latitude_deg: metar.lat?,
        longitude_deg: metar.lon?,
        observed_unix: metar.obs_time?,
        raw: metar.raw_ob.unwrap_or_default(),
        temperature_c: metar.temp,
        dewpoint_c: metar.dewp,
        altimeter_in_hg: metar.altim.map(|hpa| hpa / HPA_PER_IN_HG),
        conditions: conditions(Reported {
            wdir: metar.wdir,
            wspd: metar.wspd,
            wgst: metar.wgst,
            visib: metar.visib,
            vert_vis: metar.vert_vis,
            wx_string: metar.wx_string,
            clouds: metar.clouds.unwrap_or_default(),
        }),
    })
}

fn forecast(taf: Taf) -> Option<StationForecast> {
    let (valid_from_unix, valid_to_unix) = (taf.valid_time_from?, taf.valid_time_to?);
    Some(StationForecast {
        station: taf.icao_id?,
        latitude_deg: taf.lat?,
        longitude_deg: taf.lon?,
        issued_unix: taf.issue_time.as_deref().and_then(iso_to_unix),
        valid_from_unix,
        valid_to_unix,
        raw: taf.raw_taf.unwrap_or_default(),
        periods: taf
            .fcsts
            .unwrap_or_default()
            .into_iter()
            .map(|group| period(group, valid_from_unix, valid_to_unix))
            .collect(),
    })
}

fn period(group: Group, valid_from_unix: i64, valid_to_unix: i64) -> ForecastPeriod {
    let kind = match group.fcst_change.as_deref() {
        Some("TEMPO") => PeriodKind::Temporary,
        Some("PROB") => PeriodKind::Probable,
        Some("BECMG") => PeriodKind::Becoming,
        _ => PeriodKind::Prevailing,
    };
    ForecastPeriod {
        kind,
        from_unix: group.time_from.unwrap_or(valid_from_unix),
        to_unix: group.time_to.unwrap_or(valid_to_unix),
        complete_unix: group.time_bec,
        probability_pct: group
            .probability
            .filter(|p| (1.0..=100.0).contains(p))
            .map(|p| p as u8),
        conditions: conditions(Reported {
            wdir: group.wdir,
            wspd: group.wspd,
            wgst: group.wgst,
            visib: group.visib,
            vert_vis: group.vert_vis,
            wx_string: group.wx_string,
            clouds: group.clouds.unwrap_or_default(),
        }),
    }
}

fn conditions(reported: Reported) -> Conditions {
    let (visibility_sm, visibility_or_more) = visibility(reported.visib.as_ref());
    // An obscured sky is written as a vertical visibility in hundreds of feet.
    let obscured_ft = reported.vert_vis.map(|hundreds| hundreds * 100.0);
    let layer_ft = reported
        .clouds
        .iter()
        .filter(|cloud| matches!(cloud.cover.as_deref(), Some("BKN" | "OVC" | "OVX")))
        .filter_map(|cloud| cloud.base)
        .reduce(f64::min);
    let ceiling_ft = match (obscured_ft, layer_ft) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    Conditions {
        wind_from_deg: match reported.wdir {
            Some(Loose::Number(degrees)) if reported.wspd.is_some_and(|kt| kt > 0.0) => {
                Some(degrees)
            }
            _ => None,
        },
        wind_kt: reported.wspd,
        gust_kt: reported.wgst,
        visibility_sm,
        visibility_or_more,
        ceiling_ft: ceiling_ft.map(|feet| feet.max(0.0) as u32),
        sky_reported: ceiling_ft.is_some()
            || reported.clouds.iter().any(|cloud| {
                matches!(
                    cloud.cover.as_deref(),
                    Some("CLR" | "SKC" | "NSC" | "NCD" | "CAVOK" | "FEW" | "SCT")
                )
            }),
        weather: reported
            .wx_string
            .filter(|text| !text.is_empty())
            .map(|groups| present_weather(&groups)),
    }
}

fn visibility(value: Option<&Loose>) -> (Option<f64>, bool) {
    match value {
        Some(Loose::Number(miles)) => (Some(*miles), false),
        Some(Loose::Text(text)) => {
            let or_more = text.ends_with('+');
            (text.trim_end_matches('+').parse().ok(), or_more)
        }
        None => (None, false),
    }
}
