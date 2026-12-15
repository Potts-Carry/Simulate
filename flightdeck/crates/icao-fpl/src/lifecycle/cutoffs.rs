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

    /// Human-readable center group description for refusal messages.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Standard => "Standard ARTCC (46 min amend / 30 min cancel)",
            Self::Anchorage => "Anchorage ARTCC (60 min cutoff)",
            Self::Boston => "Boston ARTCC (75 min cutoff)",
            Self::IndianapolisOrNewYork => "Indianapolis / New York ARTCC (80 min cutoff)",
            Self::GuamOrHonolulu => "Guam / Honolulu ARTCC (24 hour cutoff)",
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
