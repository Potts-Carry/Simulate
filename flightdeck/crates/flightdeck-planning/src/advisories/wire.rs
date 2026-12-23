//! The AWC data API's advisory and pilot report records.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{
    Advisory, AdvisoryBase, AdvisoryTop, GairmetSnapshots, Hazard, PilotReport, SNAPSHOT_HALF_S,
};
use crate::awc::{iso_to_unix, parse_list};
use crate::error::TerminalError;
use crate::plain_words::reported_intensity;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sigmet {
    series_id: Option<String>,
    valid_time_from: Option<i64>,
    valid_time_to: Option<i64>,
    hazard: Option<String>,
    #[serde(rename = "altitudeHi1")]
    top_ft: Option<i32>,
    #[serde(rename = "altitudeHi2")]
    second_top_ft: Option<i32>,
    #[serde(rename = "altitudeLow1")]
    base_ft: Option<i32>,
    #[serde(rename = "altitudeLow2")]
    second_base_ft: Option<i32>,
    raw_air_sigmet: Option<String>,
    coords: Option<Vec<Vertex>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Gairmet {
    tag: Option<String>,
    issue_time: Option<i64>,
    valid_time: Option<String>,
    hazard: Option<String>,
    geom: Option<String>,
    top: Option<String>,
    base: Option<String>,
    #[serde(rename = "fzlbase")]
    lowest_freezing: Option<String>,
    #[serde(rename = "fzltop")]
    highest_freezing: Option<String>,
    #[serde(rename = "due_to")]
    due_to: Option<String>,
    product: Option<String>,
    coords: Option<Vec<Vertex>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pirep {
    obs_time: Option<i64>,
    lat: Option<f64>,
    lon: Option<f64>,
    #[serde(rename = "fltLvl")]
    flight_level: Option<f64>,
    #[serde(rename = "fltLvlType")]
    level_type: Option<String>,
    ac_type: Option<String>,
    #[serde(rename = "tbInt1")]
    turbulence: Option<String>,
    #[serde(rename = "icgInt1")]
    icing: Option<String>,
    raw_ob: Option<String>,
}

/// SIGMETs write coordinates as numbers and G-AIRMETs as text.
#[derive(Deserialize)]
struct Vertex {
    lat: Degrees,
    lon: Degrees,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Degrees {
    Number(f64),
    Text(String),
}

impl Degrees {
    fn value(&self) -> Option<f64> {
        match self {
            Self::Number(degrees) => Some(*degrees),
            Self::Text(text) => text.trim().parse().ok(),
        }
    }
}

pub(super) fn sigmets(bytes: &[u8]) -> Result<Vec<Advisory>, TerminalError> {
    let records: Vec<Sigmet> = parse_list(bytes, "SIGMET")?;
    Ok(records.into_iter().filter_map(sigmet).collect())
}

pub(super) fn gairmets(bytes: &[u8]) -> Result<GairmetSnapshots, TerminalError> {
    let records: Vec<Gairmet> = parse_list(bytes, "G-AIRMET")?;
    let mut issued_unix: BTreeMap<i64, i64> = BTreeMap::new();
    for record in &records {
        if let Some(valid) = record.valid_time.as_deref().and_then(iso_to_unix) {
            let issued = issued_unix.entry(valid).or_default();
            *issued = record.issue_time.unwrap_or_default().max(*issued);
        }
    }
    Ok(GairmetSnapshots {
        issued_unix,
        advisories: records.into_iter().filter_map(gairmet).collect(),
    })
}

pub(super) fn pilot_reports(bytes: &[u8]) -> Result<Vec<PilotReport>, TerminalError> {
    let records: Vec<Pirep> = parse_list(bytes, "PIREP")?;
    Ok(records.into_iter().filter_map(pirep).collect())
}

fn sigmet(record: Sigmet) -> Option<Advisory> {
    let hazard = hazard(record.hazard.as_deref());
    let kind = if hazard == Hazard::Convection {
        "Convective SIGMET"
    } else {
        "SIGMET"
    };
    Some(Advisory {
        name: record
            .series_id
            .map_or_else(|| kind.to_owned(), |id| format!("{kind} {id}")),
        hazard,
        is_sigmet: true,
        from_unix: record.valid_time_from?,
        to_unix: record.valid_time_to?,
        base: match lowest(record.base_ft, record.second_base_ft) {
            Some(feet) if feet > 0 => AdvisoryBase::Feet(feet),
            _ => AdvisoryBase::Surface,
        },
        top: match record.top_ft.max(record.second_top_ft) {
            // Only the text tells a top from a height that the tops are above.
            Some(feet) if says_tops_above(record.raw_air_sigmet.as_deref()) => {
                AdvisoryTop::Above(feet)
            }
            Some(feet) => AdvisoryTop::Feet(feet),
            None => AdvisoryTop::Unpublished,
        },
        text: record.raw_air_sigmet,
        outline: outline(record.coords.as_deref()?)?,
    })
}

fn gairmet(record: Gairmet) -> Option<Advisory> {
    if record.geom.as_deref() != Some("AREA") || record.hazard.as_deref() == Some("M_FZLVL") {
        return None;
    }
    let at = iso_to_unix(record.valid_time.as_deref()?)?;
    let family = match record.product.as_deref() {
        Some("SIERRA") => " Sierra",
        Some("TANGO") => " Tango",
        Some("ZULU") => " Zulu",
        _ => "",
    };
    Some(Advisory {
        name: format!(
            "G-AIRMET{family} {}",
            record.tag.as_deref().unwrap_or_default()
        )
        .trim_end()
        .to_owned(),
        hazard: hazard(record.hazard.as_deref()),
        is_sigmet: false,
        from_unix: at - SNAPSHOT_HALF_S,
        to_unix: at + SNAPSHOT_HALF_S,
        base: match record.base.as_deref() {
            Some("FZL") => AdvisoryBase::FreezingLevel {
                lowest_ft: record
                    .lowest_freezing
                    .as_deref()
                    .and_then(hundreds)
                    .unwrap_or(0),
                highest_ft: record.highest_freezing.as_deref().and_then(hundreds),
            },
            Some(text) => hundreds(text).map_or(AdvisoryBase::Surface, AdvisoryBase::Feet),
            None => AdvisoryBase::Surface,
        },
        top: record
            .top
            .as_deref()
            .and_then(hundreds)
            .map_or(AdvisoryTop::Unpublished, AdvisoryTop::Feet),
        text: record.due_to,
        outline: outline(record.coords.as_deref()?)?,
    })
}

fn pirep(record: Pirep) -> Option<PilotReport> {
    let reported = |code: Option<String>| {
        code.filter(|code| !code.is_empty())
            .map(|code| reported_intensity(&code))
    };
    Some(PilotReport {
        observed_unix: record.obs_time?,
        latitude_deg: record.lat?,
        longitude_deg: record.lon?,
        // `DURC`, `DURD` and `UNKN` mean the level is not a number; the API then writes zero.
        altitude_ft: record
            .flight_level
            .filter(|_| record.level_type.as_deref() == Some("OTHER"))
            .map(|level| level * 100.0),
        aircraft: record.ac_type.unwrap_or_default(),
        turbulence: reported(record.turbulence),
        icing: reported(record.icing),
        raw: record.raw_ob?,
    })
}

fn hazard(code: Option<&str>) -> Hazard {
    match code {
        Some("CONVECTIVE" | "CONV" | "TS") => Hazard::Convection,
        Some("ICE" | "ICING") => Hazard::Icing,
        Some("TURB" | "TURB-HI" | "TURB-LO" | "TURBULENCE") => Hazard::Turbulence,
        Some("IFR") => Hazard::InstrumentConditions,
        Some("MT_OBSC") => Hazard::MountainObscuration,
        Some("LLWS") => Hazard::LowLevelWindShear,
        Some("SFC_WND") => Hazard::StrongSurfaceWind,
        Some("ASH" | "VA") => Hazard::VolcanicAsh,
        _ => Hazard::Other,
    }
}

fn lowest(a: Option<i32>, b: Option<i32>) -> Option<i32> {
    a.into_iter().chain(b).min()
}

fn says_tops_above(text: Option<&str>) -> bool {
    text.is_some_and(|text| {
        let words: Vec<&str> = text.split_whitespace().collect();
        words.windows(2).any(|pair| pair == ["TOPS", "ABV"])
    })
}

fn hundreds(text: &str) -> Option<i32> {
    text.trim().parse::<i32>().ok().map(|level| level * 100)
}

fn outline(vertices: &[Vertex]) -> Option<Vec<(f64, f64)>> {
    let points: Vec<(f64, f64)> = vertices
        .iter()
        .map(|vertex| vertex.lat.value().zip(vertex.lon.value()))
        .collect::<Option<_>>()?;
    (points.len() >= 3).then_some(points)
}
