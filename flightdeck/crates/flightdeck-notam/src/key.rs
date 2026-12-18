//! Canonical cross-source NOTAM identity, facility matching, and condition normalization.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Deterministic cross-source NOTAM primary key (`fdc:`, `dom:`, `icao:`, `raw:`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CanonicalKey {
    /// FAA FDC notice number (for example `"6/3491"` from `"!FDC 6/3491"` or `"tfr-0-6/3491"`).
    Fdc(String),
    /// US domestic notice (`"EWR"`, `"12/045"` from `"!EWR 12/045"`).
    Domestic {
        /// Issuing/affected accountability facility.
        facility: String,
        /// Sequence pair (`"12/045"`).
        number: String,
    },
    /// ICAO series notice (`"KBDL"`, `"A5543/26"` from either `"A5543/26 KBDL"` or `"KBDL A5543/26"`).
    Icao {
        /// ICAO aerodrome or FIR code.
        location: String,
        /// Letter + 4 digits + slash + 2 year digits (`"A5543/26"`).
        number: String,
    },
    /// Fallback normalized raw identifier when no standard format matches.
    Raw(String),
}

impl CanonicalKey {
    /// Stable wire string representation (`"fdc:6/3491"`, `"dom:EWR:12/045"`, `"icao:KBDL:A5543/26"`).
    #[must_use]
    pub fn as_wire_key(&self) -> String {
        match self {
            Self::Fdc(id) => format!("fdc:{id}"),
            Self::Domestic { facility, number } => format!("dom:{facility}:{number}"),
            Self::Icao { location, number } => format!("icao:{location}:{number}"),
            Self::Raw(raw) => format!("raw:{raw}"),
        }
    }

    /// Parses a wire key produced by [`Self::as_wire_key`], falling back to [`parse_canonical_key`].
    #[must_use]
    pub fn from_wire_key(wire: &str) -> Self {
        if let Some(id) = wire.strip_prefix("fdc:") {
            return Self::Fdc(id.to_owned());
        }
        if let Some(rest) = wire.strip_prefix("dom:")
            && let Some((facility, number)) = rest.split_once(':')
        {
            return Self::Domestic {
                facility: facility.to_owned(),
                number: number.to_owned(),
            };
        }
        if let Some(rest) = wire.strip_prefix("icao:")
            && let Some((location, number)) = rest.split_once(':')
        {
            return Self::Icao {
                location: location.to_owned(),
                number: number.to_owned(),
            };
        }
        if let Some(raw) = wire.strip_prefix("raw:") {
            return Self::Raw(raw.to_owned());
        }
        parse_canonical_key(wire, None)
    }

    /// Returns the short `"X/NNNN"` FDC identifier when this key is [`Self::Fdc`].
    #[must_use]
    pub fn fdc_short_id(&self) -> Option<&str> {
        match self {
            Self::Fdc(id) => Some(id.as_str()),
            _ => None,
        }
    }

    /// Returns the associated location/facility code if present.
    #[must_use]
    pub fn facility(&self) -> Option<&str> {
        match self {
            Self::Fdc(_) => Some("FDC"),
            Self::Domestic { facility, .. } => Some(facility.as_str()),
            Self::Icao { location, .. } => Some(location.as_str()),
            Self::Raw(_) => None,
        }
    }
}

impl fmt::Display for CanonicalKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.as_wire_key())
    }
}

/// Normalizes an arbitrary NOTAM or briefing identifier into a [`CanonicalKey`].
///
/// Unifies FDC formats (`"!FDC 6/3491"`, `"FDC 6/3491"`, `"6/3491"`, `"tfr-0-6/3491"`),
/// ICAO word orders (`"A5543/26 KBDL"` and `"KBDL A5543/26"`), and US domestic identifiers.
#[must_use]
pub fn parse_canonical_key(raw_id: &str, location_hint: Option<&str>) -> CanonicalKey {
    if let Some(fdc_id) = strip_leidos_tfr_fdc(raw_id.trim()) {
        return CanonicalKey::Fdc(fdc_id);
    }
    let cleaned = raw_id.trim().to_ascii_uppercase();
    let cleaned = cleaned.trim_start_matches('!');
    let tokens: Vec<&str> = cleaned.split_whitespace().collect();
    if let [first] = tokens.as_slice() {
        return parse_single_token(first, location_hint);
    }
    if let [first, second] = tokens.as_slice() {
        if *first == "FDC" && is_fdc_number(second) {
            return CanonicalKey::Fdc((*second).to_owned());
        }
        if is_icao_number(first) && !second.is_empty() {
            return CanonicalKey::Icao {
                location: (*second).to_owned(),
                number: (*first).to_owned(),
            };
        }
        if is_icao_number(second) && !first.is_empty() {
            return CanonicalKey::Icao {
                location: (*first).to_owned(),
                number: (*second).to_owned(),
            };
        }
        if is_domestic_number(second) && !first.is_empty() {
            return CanonicalKey::Domestic {
                facility: (*first).to_owned(),
                number: (*second).to_owned(),
            };
        }
    }
    CanonicalKey::Raw(tokens.join(" "))
}

fn parse_single_token(token: &str, location_hint: Option<&str>) -> CanonicalKey {
    let hint = location_hint
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);
    if is_fdc_number(token) {
        return CanonicalKey::Fdc(token.to_owned());
    }
    if is_icao_number(token)
        && let Some(location) = hint
    {
        return CanonicalKey::Icao {
            location,
            number: token.to_owned(),
        };
    }
    if is_domestic_number(token)
        && let Some(facility) = hint
    {
        return CanonicalKey::Domestic {
            facility,
            number: token.to_owned(),
        };
    }
    CanonicalKey::Raw(token.to_owned())
}

fn strip_leidos_tfr_fdc(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let rest = lower.strip_prefix("tfr-")?;
    let (_, tail) = rest.split_once('-')?;
    let tail_up = tail.trim().to_ascii_uppercase();
    if is_fdc_number(&tail_up) {
        Some(tail_up)
    } else {
        None
    }
}

/// Checks FAA FDC `D/DDDD` format (`"6/3491"`).
#[must_use]
pub fn is_fdc_number(token: &str) -> bool {
    matches!(token.as_bytes(), [b'0'..=b'9', b'/', rest @ ..]
        if rest.len() == 4 && rest.iter().all(u8::is_ascii_digit))
}

/// Checks US domestic `MM/NNN` (`"12/045"` or `"06/001"`).
fn is_domestic_number(token: &str) -> bool {
    let Some((mm, nnn)) = token.split_once('/') else {
        return false;
    };
    (1..=2).contains(&mm.len())
        && mm.bytes().all(|b| b.is_ascii_digit())
        && (1..=3).contains(&nnn.len())
        && nnn.bytes().all(|b| b.is_ascii_digit())
}

/// Checks ICAO series `ANNNN/YY` (`"A5543/26"`, `"V0123/26"`).
fn is_icao_number(token: &str) -> bool {
    let Some((series, year)) = token.split_once('/') else {
        return false;
    };
    year.len() == 2
        && year.bytes().all(|b| b.is_ascii_digit())
        && series.len() == 5
        && matches!(series.as_bytes().first(), Some(b'A'..=b'Z'))
        && series
            .get(1..)
            .is_some_and(|rest| rest.bytes().all(|b| b.is_ascii_digit()))
}

/// Normalizes a NOTAM condition body for DOM <-> ICAO twin suppression.
#[must_use]
pub fn normalize_condition_text(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_uppercase()
}

/// Normalizes a facility identifier for grouping (`"KEWR"` -> `"EWR"` for 4-letter US `K...` codes).
#[must_use]
pub fn normalize_facility_code(code: &str) -> String {
    let upper = code.trim().to_ascii_uppercase();
    if upper.len() == 4
        && upper.starts_with('K')
        && let Some(short) = upper.get(1..)
    {
        return short.to_owned();
    }
    upper
}

/// Returns `true` when two airport/facility identifiers refer to the same facility (`EWR` == `KEWR`).
#[must_use]
pub fn facilities_match(lhs: &str, rhs: &str) -> bool {
    let a = lhs.trim().to_ascii_uppercase();
    let b = rhs.trim().to_ascii_uppercase();
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    normalize_facility_code(&a) == normalize_facility_code(&b)
}
