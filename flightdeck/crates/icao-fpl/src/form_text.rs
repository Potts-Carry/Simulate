//! Translates between what a pilot writes on the filing form and what the plan stores.
//!
//! Everything that [`show_form_text`] returns can be typed back in, and so can the ICAO form of
//! every value.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::error::ValidationIssue;
use crate::icao::{AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm};

/// What a field of the form holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FormTextKind {
    /// Place of departure, which may be `AFIL`.
    Departure,
    /// Any other place on the form.
    Aerodrome,
    /// Cruising speed.
    Speed,
    /// Cruising level.
    Level,
    /// Cruising level of a plan that may name a VFR altitude, such as `VFR/055`.
    LevelOrVfrAltitude,
    /// Hours and minutes.
    Duration,
    /// Number of people on board.
    People,
    /// Codes, sent in capitals.
    Code,
    /// Anything else, kept as it is written.
    Words,
}

/// What a text on the form means.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FormReading {
    /// The value to store. Empty text is a value, too: it clears the field.
    Value(String),
    /// Why the text cannot be used, in words for the pilot.
    Problem(String),
}

/// A stored value in the words of a pilot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownFormText {
    /// The value to read.
    pub text: String,
    /// The value to edit. It has no comma, which would stay in place while the digits around it change.
    pub editable: String,
    /// Unit of the text, when the text does not name its own.
    pub unit: Option<String>,
}

/// Shows a stored value.
#[must_use]
pub fn show_form_text(stored: &str, kind: FormTextKind) -> ShownFormText {
    let text = match kind {
        FormTextKind::Speed => shown_speed(stored),
        FormTextKind::Level | FormTextKind::LevelOrVfrAltitude => shown_level(stored),
        FormTextKind::Duration => shown_duration(stored),
        _ => stored.to_owned(),
    };
    let unit = form_text_unit(&text, kind).map(str::to_owned);
    ShownFormText {
        editable: match unit {
            Some(_) => text.replace(',', ""),
            None => text.clone(),
        },
        text,
        unit,
    }
}

/// Unit to show after `text`, when the text does not name its own.
///
/// Up to three digits of a level are hundreds of feet, not feet.
#[must_use]
pub fn form_text_unit(text: &str, kind: FormTextKind) -> Option<&'static str> {
    let is_number = text.bytes().all(|b| b.is_ascii_digit() || b == b',');
    let digits = text.bytes().filter(u8::is_ascii_digit).count();
    match kind {
        FormTextKind::Speed if is_number && digits > 0 => Some("kt"),
        FormTextKind::Level | FormTextKind::LevelOrVfrAltitude if is_number && digits > 3 => {
            Some("ft")
        }
        _ => None,
    }
}

/// Reads what a pilot wrote.
#[must_use]
pub fn read_form_text(text: &str, kind: FormTextKind) -> FormReading {
    let text = text.trim();
    if text.is_empty() {
        return FormReading::Value(String::new());
    }
    let read = match kind {
        FormTextKind::Words => Ok(text.to_owned()),
        FormTextKind::Code => Ok(text.to_ascii_uppercase()),
        FormTextKind::Departure => read_aerodrome(text, true),
        FormTextKind::Aerodrome => read_aerodrome(text, false),
        FormTextKind::Speed => read_speed(&compact(text)),
        FormTextKind::Level => read_level(&compact(text), false),
        FormTextKind::LevelOrVfrAltitude => read_level(&compact(text), true),
        FormTextKind::Duration => read_duration(text),
        FormTextKind::People => read_people(&text.to_ascii_uppercase()),
    };
    read.map_or_else(FormReading::Problem, FormReading::Value)
}

fn shown_speed(stored: &str) -> String {
    match CruisingSpeed::parse(stored) {
        Ok(CruisingSpeed::Knots(knots)) => knots.to_string(),
        _ => stored.to_owned(),
    }
}

fn shown_level(stored: &str) -> String {
    match CruisingLevel::parse(stored) {
        // Three digits alone would be read as hundreds of feet.
        Ok(CruisingLevel::AltitudeHundredsFt(hundreds @ ..=9)) => format!("{hundreds}00 ft"),
        // A number of feet from here up would be read as a flight level.
        Ok(CruisingLevel::AltitudeHundredsFt(hundreds @ ..=179)) => {
            format!("{},{}00", hundreds / 10, hundreds % 10)
        }
        Ok(CruisingLevel::FlightLevel(level)) => format!("FL{level:03}"),
        _ => stored.to_owned(),
    }
}

fn shown_duration(stored: &str) -> String {
    DurationHm::parse_hhmm(stored).map_or_else(
        || stored.to_owned(),
        |d| format!("{}:{:02}", d.total_minutes / 60, d.total_minutes % 60),
    )
}

fn compact(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect::<String>()
        .to_ascii_uppercase()
}

fn digits(text: &str) -> Option<u32> {
    let is_number = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    is_number.then(|| text.parse().ok()).flatten()
}

fn read_aerodrome(text: &str, can_file_in_flight: bool) -> Result<String, String> {
    match AerodromeLocation::parse(text) {
        Ok(AerodromeLocation::Afil) if !can_file_in_flight => {
            Err("Only a departure can be filed in flight.".to_owned())
        }
        Ok(place) => Ok(place.as_str().to_owned()),
        Err(_) => Err(
            "Write an airport code such as KEWR, a fix, a position such as 4035N07425W, or ZZZZ if \
             the place has no code."
                .to_owned(),
        ),
    }
}

fn read_speed(text: &str) -> Result<String, String> {
    let speed = if let Some(mach) = text.strip_prefix('M') {
        CruisingSpeed::parse(&format!("M{}", mach_hundredths(mach)))
    } else if let Some(kph) = text.strip_prefix('K') {
        CruisingSpeed::parse(&format!("K{kph:0>4}"))
    } else {
        CruisingSpeed::parse(text.strip_suffix("KT").unwrap_or(text))
    };
    speed.map(|s| s.to_icao()).map_err(|issue| {
        if issue.code.ends_with("_out_of_range") {
            issue.message
        } else {
            "Write knots, as in 115, or a Mach number, as in M084.".to_owned()
        }
    })
}

/// Pilots write Mach 0.84 as `.84`, `0.84` or `84`. The ICAO form is its hundredths, `084`.
fn mach_hundredths(mach: &str) -> String {
    match mach.split_once('.') {
        Some((whole, fraction)) => format!("{whole:0>1}{fraction:0<2}"),
        None => format!("{mach:0>3}"),
    }
}

fn read_level(text: &str, allows_vfr_altitude: bool) -> Result<String, String> {
    if text.starts_with("VFR/") && !allows_vfr_altitude {
        return Err("Only an IFR plan can have a VFR altitude.".to_owned());
    }
    // Up to three digits are hundreds of feet, as pilots and the ICAO form write them, unless the
    // unit says otherwise.
    let feet = match text.strip_suffix("FT") {
        Some(number) => digits(number),
        None => digits(text).filter(|_| text.len() > 3),
    };
    let icao = match feet {
        Some(feet) if feet % 100 != 0 => {
            return Err("Write whole hundreds of feet, as in 5,500.".to_owned());
        }
        Some(feet) => format!("{:03}", feet / 100),
        None => match text.strip_prefix("FL") {
            Some(level) => format!("F{level:0>3}"),
            None => text.to_owned(),
        },
    };
    CruisingLevel::parse(&icao)
        .map(|level| level.to_icao())
        .map_err(|issue| level_problem(&issue).to_owned())
}

fn level_problem(issue: &ValidationIssue) -> &str {
    match issue.code.as_str() {
        "altitude_out_of_range" => "Write 100 ft or more, as in 5,500.",
        "flight_level_out_of_range" => "Write a flight level above 0, as in FL210.",
        "invalid_vfr_altitude" | "vfr_altitude_out_of_range" => {
            "Write hundreds of feet up to 17,900 ft, as in VFR/055."
        }
        "metric_level_out_of_range" => &issue.message,
        _ => "Write feet, as in 5,500, a flight level, as in FL210, or VFR.",
    }
}

fn read_duration(text: &str) -> Result<String, String> {
    let hint = || "Write hours and minutes, as in 1:15.".to_owned();
    let (hours, minutes) = match text.split_once(':') {
        Some((hours, minutes)) => (hours, minutes),
        None if text.is_ascii() && (3..=4).contains(&text.len()) => {
            text.split_at(text.len().saturating_sub(2))
        }
        None => return Err(hint()),
    };
    match (digits(hours), digits(minutes)) {
        (Some(h), Some(m)) if hours.len() <= 2 && minutes.len() == 2 && m < 60 => {
            Ok(format!("{h:02}{m:02}"))
        }
        _ => Err(hint()),
    }
}

fn read_people(text: &str) -> Result<String, String> {
    let is_allowed = |c: char| c.is_ascii_alphanumeric() || c == ' ' || c == '\\';
    if text.len() > 30 || !text.chars().all(is_allowed) {
        return Err(
            "Write a number, or TBN if it is not known yet. Letters, digits, spaces and \\ can be \
             sent, up to 30 of them."
                .to_owned(),
        );
    }
    match digits(text) {
        Some(0) => Err("Write a number above 0, or TBN if it is not known yet.".to_owned()),
        Some(count) => Ok(count.to_string()),
        None => Ok(text.to_owned()),
    }
}
