//! ARTCC departure cutoff windows for IFR amendment and cancellation (C-04B, C-06B).

use serde::{Deserialize, Serialize};

use crate::icao::AerodromeLocation;

/// ARTCC cutoff group governing IFR amend and cancel lead-time windows (C-04B, C-06B).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtccCutoffGroup {
    /// Standard CONUS / default center (`46` min amend cutoff, `30` min cancel cutoff).
    #[default]
    Standard,
    /// Anchorage (`ZAN`): `60` min cutoff.
    Anchorage,
    /// Boston (`ZBW`): `75` min cutoff.
    Boston,
    /// Indianapolis (`ZID`) and New York (`ZNY`): `80` min cutoff.
    IndianapolisOrNewYork,
    /// Guam (`ZUA`) and Honolulu (`ZHN`): `24` hours (`1440` min) cutoff.
    GuamOrHonolulu,
}

impl ArtccCutoffGroup {
    /// Minimum seconds before departure required to amend an IFR plan.
    #[must_use]
    pub const fn amend_cutoff_secs(self) -> i64 {
        match self {
            Self::Standard => 46 * 60,
            Self::Anchorage => 60 * 60,
            Self::Boston => 75 * 60,
            Self::IndianapolisOrNewYork => 80 * 60,
            Self::GuamOrHonolulu => 24 * 3600,
        }
    }

    /// Seconds threshold at or below which canceling an IFR plan is refused (`C-06B`).
    #[must_use]
    pub const fn cancel_cutoff_secs(self) -> i64 {
        match self {
            Self::Standard => 30 * 60,
            Self::Anchorage => 60 * 60 - 1,
            Self::Boston => 75 * 60 - 1,
            Self::IndianapolisOrNewYork => 80 * 60 - 1,
            Self::GuamOrHonolulu => 24 * 3600 - 1,
        }
    }

    /// Maps a 3-letter ARTCC identifier (e.g. `"ZAN"`, `"ZBW"`, `"ZID"`, `"ZNY"`, `"ZUA"`, `"ZHN"`)
    /// from airport NASR metadata or relay responses into its cutoff group.
    #[must_use]
    pub fn from_artcc_id(artcc: &str) -> Self {
        match artcc.trim().to_ascii_uppercase().as_str() {
            "ZAN" | "ANC" => Self::Anchorage,
            "ZBW" | "BOS" => Self::Boston,
            "ZID" | "IND" | "ZNY" | "NY" => Self::IndianapolisOrNewYork,
            "ZUA" | "GUM" | "ZHN" | "HNL" => Self::GuamOrHonolulu,
            _ => Self::Standard,
        }
    }

    /// Infers the ARTCC cutoff group from a departure aerodrome identifier when not explicitly provided.
    #[must_use]
    pub fn infer_from_departure(departure: Option<&AerodromeLocation>) -> Self {
        let Some(loc) = departure else {
            return Self::Standard;
        };
        let code = loc.as_str().trim().to_ascii_uppercase();
        if code.starts_with("PA") || matches!(code.as_str(), "ANC" | "FAI" | "JNU" | "ZAN") {
            return Self::Anchorage;
        }
        if code.starts_with("PH")
            || code.starts_with("PG")
            || matches!(
                code.as_str(),
                "HNL" | "OGG" | "KOA" | "LIH" | "GUM" | "ZHN" | "ZUA"
            )
        {
            return Self::GuamOrHonolulu;
        }
        if matches!(
            code.as_str(),
            "KBOS"
                | "BOS"
                | "KPVD"
                | "KMHT"
                | "KPWM"
                | "KBTV"
                | "KALB"
                | "KBDL"
                | "KBGR"
                | "KACK"
                | "KMVY"
                | "KSYR"
                | "KROC"
                | "KBUF"
                | "KHYA"
                | "ZBW"
        ) {
            return Self::Boston;
        }
        if matches!(
            code.as_str(),
            "KIND"
                | "IND"
                | "KCVG"
                | "KSDF"
                | "KCMH"
                | "KDAY"
                | "KLEX"
                | "KEVV"
                | "ZID"
                | "KJFK"
                | "JFK"
                | "KLGA"
                | "LGA"
                | "KEWR"
                | "EWR"
                | "KTEB"
                | "TEB"
                | "KISP"
                | "KHPN"
                | "KPHL"
                | "PHL"
                | "KABE"
                | "KMDT"
                | "KAVP"
                | "N51"
                | "47N"
                | "KSMQ"
                | "KCDW"
                | "KMMU"
                | "KLDJ"
                | "KFRG"
                | "ZNY"
        ) {
            return Self::IndianapolisOrNewYork;
        }
        Self::Standard
    }
}

/// Says until when an IFR plan could be `done` ("amended", "cancelled"), how long it is to departure,
/// and whom to ask instead.
pub(crate) fn cutoff_refusal(done: &str, cutoff_secs: i64, lead_secs: i64) -> String {
    let limit = match (cutoff_secs + 59) / 60 {
        minutes if minutes >= 24 * 60 => format!("{} hours", minutes / 60),
        minutes => format!("{minutes} minutes"),
    };
    let departure = match lead_secs / 60 {
        1 => "is in 1 minute".to_owned(),
        minutes if minutes > 0 => format!("is in {minutes} minutes"),
        _ => "is now or past".to_owned(),
    };
    format!(
        "From this airport an IFR flight plan can be {done} until {limit} before departure, and departure {departure}. Ask ATC."
    )
}
