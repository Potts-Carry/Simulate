//! Departure, destination, and alternate aerodrome location formats (B-01, B-02).

use core::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::error::{ValidationField, ValidationIssue};

/// Error parsing an ICAO aerodrome/point location.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum LocationError {
    /// Location string was empty.
    #[error("Enter a place.")]
    Empty,
    /// Format did not match airport/point/AFIL/ZZZZ/lat-lon/FRD rules.
    #[error(
        "'{0}' is not an airport, a fix, a bearing and distance from a fix, or a latitude and longitude. Use ZZZZ if the place has no code."
    )]
    InvalidFormat(String),
}

/// Aerodrome or point accepted in Item 13 Departure, Item 16 Destination/Alternates, and Field 18 `DEP/`/`DEST/`/`ALTN/`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum AerodromeLocation {
    /// 3–4 alphanumeric airport identifier (e.g. `KEWR`, `N51`, `47N`).
    AirportIdentifier(String),
    /// 2–5 alphanumeric significant point.
    SignificantPoint(String),
    /// Airborne filing (`AFIL`), requiring Field 18 `DEP/`.
    Afil,
    /// Non-standard location (`ZZZZ`), requiring Field 18 `DEP/`/`DEST/`/`ALTN/`.
    Zzzz,
    /// 11-character latitude/longitude `aabbAcccddB` (e.g. `4035N07425W`).
    LatLon(String),
    /// 9–11 alphanumeric Fix-Radial-Distance `(A)(A)AAAaaabbb` (e.g. `SBJ090015`).
    Frd(String),
}

impl AerodromeLocation {
    /// Parses any permitted Item 13/16 location token.
    ///
    /// # Errors
    ///
    /// Returns [`LocationError`] when `raw` does not match any valid format.
    pub fn parse(raw: &str) -> Result<Self, LocationError> {
        let s = raw.trim().to_ascii_uppercase();
        if s.is_empty() {
            return Err(LocationError::Empty);
        }
        if s == "AFIL" {
            return Ok(Self::Afil);
        }
        if s == "ZZZZ" {
            return Ok(Self::Zzzz);
        }
        if is_valid_11char_latlon(&s) {
            return Ok(Self::LatLon(s));
        }
        if is_valid_aerodrome_frd(&s) {
            return Ok(Self::Frd(s));
        }
        if (3..=4).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Ok(Self::AirportIdentifier(s));
        }
        if (2..=5).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Ok(Self::SignificantPoint(s));
        }
        Err(LocationError::InvalidFormat(s))
    }

    /// Canonical uppercase ICAO string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::AirportIdentifier(s)
            | Self::SignificantPoint(s)
            | Self::LatLon(s)
            | Self::Frd(s) => s.as_str(),
            Self::Afil => "AFIL",
            Self::Zzzz => "ZZZZ",
        }
    }

    /// True when this location requires a corresponding Field 18 `DEP/`/`DEST/`/`ALTN/` entry (B-02).
    #[must_use]
    pub const fn requires_field18_detail(&self) -> bool {
        matches!(self, Self::Afil | Self::Zzzz)
    }

    /// Validates this location and its corresponding Field 18 detail when `ZZZZ` or `AFIL` is used.
    #[must_use]
    pub fn validate_with_detail(
        &self,
        loc_field: ValidationField,
        detail_field: ValidationField,
        indicator_name: &str,
        detail_value: Option<&str>,
    ) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        if self.requires_field18_detail() {
            let detail_trimmed = detail_value.map(str::trim).unwrap_or("");
            if detail_trimmed.is_empty() {
                issues.push(ValidationIssue::error(
                    detail_field,
                    format!(
                        "missing_{}",
                        indicator_name.trim_end_matches('/').to_ascii_lowercase()
                    ),
                    format!(
                        "Say in {indicator_name} where the {} is, because {} does not name a place.",
                        place_name(indicator_name),
                        self.as_str()
                    ),
                ));
            } else if let Err(err) = Self::parse_detail(detail_trimmed) {
                issues.push(ValidationIssue::error(
                    detail_field,
                    "invalid_field18_location",
                    format!("The place of the {}: {err}", place_name(indicator_name)),
                ));
            }
        }
        let _ = loc_field;
        issues
    }

    /// Validates a Field 18 `DEP/`/`DEST/`/`ALTN/` detail (same rules minus recursive `AFIL`/`ZZZZ`).
    ///
    /// # Errors
    ///
    /// Returns [`LocationError`] when `raw` is empty or does not match a valid detail location.
    pub fn parse_detail(raw: &str) -> Result<Self, LocationError> {
        let s = raw.trim().to_ascii_uppercase();
        if s == "AFIL" || s == "ZZZZ" {
            return Err(LocationError::InvalidFormat(s));
        }
        Self::parse(&s)
    }
}

/// Name of the place that a Field 18 indicator describes.
fn place_name(indicator: &str) -> &'static str {
    match indicator {
        "DEP/" => "departure",
        "DEST/" => "destination",
        _ => "alternate",
    }
}

impl fmt::Display for AerodromeLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Validates 11-character `aabbAcccddB` coordinate (`00..=90`, `00..=59`, `N|S`, `000..=180`, `00..=59`, `E|W`).
#[must_use]
pub fn is_valid_11char_latlon(s: &str) -> bool {
    if s.len() != 11 || !s.is_ascii() {
        return false;
    }
    let bytes = s.as_bytes();
    let (Some(lat_deg_s), Some(lat_min_s), Some(&lat_h)) = (s.get(0..2), s.get(2..4), bytes.get(4))
    else {
        return false;
    };
    let (Some(lon_deg_s), Some(lon_min_s), Some(&lon_h)) =
        (s.get(5..8), s.get(8..10), bytes.get(10))
    else {
        return false;
    };
    valid_lat_lon_parts(lat_deg_s, lat_min_s, lat_h, lon_deg_s, lon_min_s, lon_h)
}

/// Checks numeric degree/minute/hemisphere bounds without indexing panics.
#[must_use]
pub fn valid_lat_lon_parts(
    lat_deg_s: &str,
    lat_min_s: &str,
    lat_h: u8,
    lon_deg_s: &str,
    lon_min_s: &str,
    lon_h: u8,
) -> bool {
    if !matches!(lat_h, b'N' | b'S') || !matches!(lon_h, b'E' | b'W') {
        return false;
    }
    let Ok(lat_deg) = lat_deg_s.parse::<u16>() else {
        return false;
    };
    let Ok(lat_min) = lat_min_s.parse::<u16>() else {
        return false;
    };
    let Ok(lon_deg) = lon_deg_s.parse::<u16>() else {
        return false;
    };
    let Ok(lon_min) = lon_min_s.parse::<u16>() else {
        return false;
    };
    if !lat_deg_s.bytes().all(|b| b.is_ascii_digit())
        || !lat_min_s.bytes().all(|b| b.is_ascii_digit())
        || !lon_deg_s.bytes().all(|b| b.is_ascii_digit())
        || !lon_min_s.bytes().all(|b| b.is_ascii_digit())
    {
        return false;
    }
    let lat_ok = lat_deg < 90 && lat_min <= 59 || (lat_deg == 90 && lat_min == 0);
    let lon_ok = lon_deg < 180 && lon_min <= 59 || (lon_deg == 180 && lon_min == 0);
    lat_ok && lon_ok
}

/// Validates 9–11 alphanumeric FRD `(A)(A)AAAaaabbb` (3–5 char fix + 001..=360 + 001..=999).
#[must_use]
pub fn is_valid_aerodrome_frd(s: &str) -> bool {
    is_valid_frd_with_min_fix(s, 3, 5)
}

/// Validates FRD with configurable fix length (`2..=5` in Route of Flight per A-11, `3..=5` in Item 13/16).
#[must_use]
pub fn is_valid_frd_with_min_fix(s: &str, min_fix: usize, max_fix: usize) -> bool {
    if !s.is_ascii() || !s.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return false;
    }
    let Some(split) = s.len().checked_sub(6) else {
        return false;
    };
    if !(min_fix..=max_fix).contains(&split) {
        return false;
    }
    let Some(fix) = s.get(..split) else {
        return false;
    };
    let Some(radial_s) = s.get(split..split.saturating_add(3)) else {
        return false;
    };
    let Some(dist_s) = s.get(split.saturating_add(3)..) else {
        return false;
    };
    if !fix.bytes().any(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    if !radial_s.bytes().all(|b| b.is_ascii_digit()) || !dist_s.bytes().all(|b| b.is_ascii_digit())
    {
        return false;
    }
    let Ok(radial) = radial_s.parse::<u16>() else {
        return false;
    };
    let Ok(dist) = dist_s.parse::<u16>() else {
        return false;
    };
    (1..=360).contains(&radial) && (1..=999).contains(&dist)
}
