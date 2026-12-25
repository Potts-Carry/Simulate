//! ICAO Item 15 Cruising Speed and Level parsers and formatters (A-07, A-08, B-05).

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{ValidationField, ValidationIssue};
use crate::icao::FlightRules;

/// ICAO Item 15 Cruising Speed (TAS knots `Ndddd`, km/h `Kdddd`, or Mach `Mddd`, audit A-07).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum CruisingSpeed {
    /// True airspeed in knots (`1..=3700`), formatted as `N` + 4 digits (`N0350`).
    Knots(u16),
    /// True airspeed in kilometres per hour (`1..=9999`), formatted as `K` + 4 digits (`K0450`).
    KilometersPerHour(u16),
    /// Mach number in hundredths (`1..=500`), formatted as `M` + 3 digits (`M084`).
    Mach(u16),
}

impl CruisingSpeed {
    /// Parses `Ndddd`, `Kdddd`, `Mddd`, or knots alone, as in `350`.
    ///
    /// # Errors
    ///
    /// Returns an actionable [`ValidationIssue`] if the speed format or range is invalid.
    pub fn parse(raw: &str) -> Result<Self, ValidationIssue> {
        let s = raw.trim().to_ascii_uppercase();
        if s.is_empty() {
            return Err(ValidationIssue::error(
                ValidationField::CruisingSpeed,
                "missing_cruising_speed",
                "Enter the cruise speed.",
            ));
        }
        if let Some(rest) = s.strip_prefix('M') {
            return parse_mach_speed(rest);
        }
        if let Some(rest) = s.strip_prefix('K') {
            return parse_kph_speed(rest);
        }
        let digits = s.strip_prefix('N').unwrap_or(&s);
        if !(1..=4).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ValidationIssue::error(
                ValidationField::CruisingSpeed,
                "invalid_knot_speed",
                "Write a speed in knots as N and 4 digits, such as N0115.",
            ));
        }
        let val = digits.parse::<u16>().unwrap_or(0);
        if val == 0 || val > 3700 {
            return Err(ValidationIssue::error(
                ValidationField::CruisingSpeed,
                "knot_speed_out_of_range",
                "The speed must be 1 to 3,700 knots.",
            ));
        }
        Ok(Self::Knots(val))
    }

    /// Formats the canonical ICAO Item 15 speed string (`N0350`, `K0450`, or `M084`).
    #[must_use]
    pub fn to_icao(&self) -> String {
        match self {
            Self::Knots(kt) => format!("N{kt:04}"),
            Self::KilometersPerHour(kph) => format!("K{kph:04}"),
            Self::Mach(mach) => format!("M{mach:03}"),
        }
    }

    /// Approximate knots TAS (converting `km/h / 1.852` or Mach via ~576 kt/Mach reference).
    #[must_use]
    pub fn approx_knots(&self) -> u16 {
        match self {
            Self::Knots(kt) => *kt,
            Self::KilometersPerHour(kph) => {
                (f64::from(*kph) / 1.852).round().clamp(1.0, 3700.0) as u16
            }
            Self::Mach(mach) => ((*mach as u32 * 576) / 100).clamp(45, 3700) as u16,
        }
    }
}

fn parse_mach_speed(rest: &str) -> Result<CruisingSpeed, ValidationIssue> {
    if rest.len() != 3 || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ValidationIssue::error(
            ValidationField::CruisingSpeed,
            "invalid_mach_speed",
            "Mach cruising speed must be 'M' followed by exactly 3 digits (e.g. M084).",
        ));
    }
    let val = rest.parse::<u16>().unwrap_or(0);
    if val == 0 || val > 500 {
        return Err(ValidationIssue::error(
            ValidationField::CruisingSpeed,
            "mach_speed_out_of_range",
            "Mach cruising speed must be between M001 and M500.",
        ));
    }
    Ok(CruisingSpeed::Mach(val))
}

fn parse_kph_speed(rest: &str) -> Result<CruisingSpeed, ValidationIssue> {
    if rest.len() != 4 || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ValidationIssue::error(
            ValidationField::CruisingSpeed,
            "invalid_kph_speed",
            "Kilometers-per-hour cruising speed must be 'K' followed by exactly 4 digits (e.g. K0450).",
        ));
    }
    let val = rest.parse::<u16>().unwrap_or(0);
    if val == 0 || val > 9999 {
        return Err(ValidationIssue::error(
            ValidationField::CruisingSpeed,
            "kph_speed_out_of_range",
            "Kilometers-per-hour cruising speed must be between K0001 and K9999.",
        ));
    }
    Ok(CruisingSpeed::KilometersPerHour(val))
}

impl fmt::Display for CruisingSpeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_icao())
    }
}

/// ICAO Item 15 Cruising Level (audit A-08, B-05).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum CruisingLevel {
    /// Altitude in hundreds of feet (`A001`..=`A999`).
    AltitudeHundredsFt(u16),
    /// Flight level in hundreds of feet (`F001`..=`F999`).
    FlightLevel(u16),
    /// Metric altitude in tens of meters (`M0000`..=`M3048`).
    MetricTens(u16),
    /// Standard metric level in tens of meters (`S0000`..=`S3048`).
    StandardMetricTens(u16),
    /// Non-specific VFR cruising level (`VFR`).
    Vfr,
    /// VFR altitude on an IFR/DC SFRA plan (`VFR/001`..=`VFR/179`), preserved verbatim (B-05).
    VfrAltitudeHundredsFt(u16),
}

impl CruisingLevel {
    /// Parses any valid ICAO Item 15 level string (`F085`, `A090`, `M0230`, `S1230`, `VFR`,
    /// `VFR/012`), or hundreds of feet alone, as in `90` for 9,000 ft.
    ///
    /// States put the change from altitudes to flight levels at different heights, so any height is
    /// read in both. What one state takes is for its [`crate::policy::FilingPolicy`] to say.
    ///
    /// # Errors
    ///
    /// Returns an actionable [`ValidationIssue`] if the level format or range is invalid.
    pub fn parse(raw: &str) -> Result<Self, ValidationIssue> {
        let s = raw.trim().to_ascii_uppercase();
        if s.is_empty() {
            return Err(ValidationIssue::error(
                ValidationField::CruisingLevel,
                "missing_cruising_level",
                "Enter the cruise altitude.",
            ));
        }
        if s == "VFR" {
            return Ok(Self::Vfr);
        }
        if let Some(rest) = s.strip_prefix("VFR/") {
            return parse_vfr_nnn(rest);
        }
        if let Some(rest) = s.strip_prefix('A') {
            return parse_altitude_hundreds(rest);
        }
        if let Some(rest) = s.strip_prefix('F') {
            return parse_flight_level(rest);
        }
        if let Some(rest) = s.strip_prefix('M') {
            return parse_metric(rest, false);
        }
        if let Some(rest) = s.strip_prefix('S') {
            return parse_metric(rest, true);
        }
        if (2..=3).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()) {
            let val = s.parse::<u16>().unwrap_or(0);
            if (1..=179).contains(&val) {
                return Ok(Self::AltitudeHundredsFt(val));
            }
            if (180..=999).contains(&val) {
                return Ok(Self::FlightLevel(val));
            }
        }
        Err(ValidationIssue::error(
            ValidationField::CruisingLevel,
            "invalid_cruising_level",
            "Write the altitude like A055 for 5,500 ft or F210 for flight level 210, or write VFR.",
        ))
    }

    /// Formats the canonical ICAO Item 15 level string without rounding or alteration.
    #[must_use]
    pub fn to_icao(&self) -> String {
        match self {
            Self::AltitudeHundredsFt(val) => format!("A{val:03}"),
            Self::FlightLevel(val) => format!("F{val:03}"),
            Self::MetricTens(val) => format!("M{val:04}"),
            Self::StandardMetricTens(val) => format!("S{val:04}"),
            Self::Vfr => "VFR".to_owned(),
            Self::VfrAltitudeHundredsFt(val) => format!("VFR/{val:03}"),
        }
    }

    /// Converts feet MSL into a standard `A` or `F` level (`A055`, `F240`).
    #[must_use]
    pub fn from_feet(feet: i32) -> Self {
        let clamped_hundreds = (feet.clamp(100, 99_900) / 100) as u16;
        if clamped_hundreds >= 180 {
            Self::FlightLevel(clamped_hundreds)
        } else {
            Self::AltitudeHundredsFt(clamped_hundreds.max(1))
        }
    }

    /// The same altitude flown VFR on an IFR plan, `VFR/055` for `A055`, or the way back.
    #[must_use]
    pub fn other_vfr_form(&self) -> Option<Self> {
        match self {
            Self::AltitudeHundredsFt(val) => Some(Self::VfrAltitudeHundredsFt(*val)),
            Self::VfrAltitudeHundredsFt(val) => Some(Self::AltitudeHundredsFt(*val)),
            Self::FlightLevel(_)
            | Self::MetricTens(_)
            | Self::StandardMetricTens(_)
            | Self::Vfr => None,
        }
    }

    /// Approximate altitude in feet MSL (for briefing drafts and display).
    #[must_use]
    pub fn approx_feet(&self) -> i32 {
        match self {
            Self::AltitudeHundredsFt(v) | Self::FlightLevel(v) | Self::VfrAltitudeHundredsFt(v) => {
                i32::from(*v) * 100
            }
            Self::MetricTens(m) | Self::StandardMetricTens(m) => {
                ((f64::from(*m) * 10.0) * 3.280_84).round() as i32
            }
            Self::Vfr => 3_500,
        }
    }

    /// Validates rule compatibility (e.g. `VFR/nnn` is permitted ONLY on IFR plans per B-05).
    #[must_use]
    pub fn validate_for_rules(&self, rules: FlightRules) -> Option<ValidationIssue> {
        if matches!(self, Self::VfrAltitudeHundredsFt(_)) && rules == FlightRules::Vfr {
            return Some(ValidationIssue::error(
                ValidationField::CruisingLevel,
                "vfr_nnn_requires_ifr",
                "Cruising level format VFR/nnn is only valid on an IFR flight plan (such as DC SFRA).",
            ));
        }
        None
    }
}

impl fmt::Display for CruisingLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_icao())
    }
}

fn parse_vfr_nnn(rest: &str) -> Result<CruisingLevel, ValidationIssue> {
    if rest.len() != 3 || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ValidationIssue::error(
            ValidationField::CruisingLevel,
            "invalid_vfr_altitude",
            "VFR altitude must use VFR/nnn with 3 digits in hundreds of feet (e.g. VFR/012).",
        ));
    }
    let val = rest.parse::<u16>().unwrap_or(0);
    if !(1..=179).contains(&val) {
        return Err(ValidationIssue::error(
            ValidationField::CruisingLevel,
            "vfr_altitude_out_of_range",
            "VFR/nnn altitude must be between VFR/001 (100 ft) and VFR/179 (17,900 ft).",
        ));
    }
    Ok(CruisingLevel::VfrAltitudeHundredsFt(val))
}

fn parse_altitude_hundreds(rest: &str) -> Result<CruisingLevel, ValidationIssue> {
    match hundreds_of_feet(rest) {
        Some(0) => Err(ValidationIssue::error(
            ValidationField::CruisingLevel,
            "altitude_out_of_range",
            "The altitude must be 100 ft, written A001, or more.",
        )),
        Some(val) => Ok(CruisingLevel::AltitudeHundredsFt(val)),
        None => Err(ValidationIssue::error(
            ValidationField::CruisingLevel,
            "invalid_altitude_level",
            "Altitude level must be 'A' followed by 3 digits (e.g. A090).",
        )),
    }
}

fn parse_flight_level(rest: &str) -> Result<CruisingLevel, ValidationIssue> {
    match hundreds_of_feet(rest) {
        Some(0) => Err(ValidationIssue::error(
            ValidationField::CruisingLevel,
            "flight_level_out_of_range",
            "The flight level must be F001 or more.",
        )),
        Some(val) => Ok(CruisingLevel::FlightLevel(val)),
        None => Err(ValidationIssue::error(
            ValidationField::CruisingLevel,
            "invalid_flight_level",
            "Flight level must be 'F' followed by 3 digits (e.g. F190).",
        )),
    }
}

fn hundreds_of_feet(digits: &str) -> Option<u16> {
    let is_written_in_full = digits.len() == 3 && digits.bytes().all(|b| b.is_ascii_digit());
    is_written_in_full.then(|| digits.parse().ok()).flatten()
}

fn parse_metric(rest: &str, standard: bool) -> Result<CruisingLevel, ValidationIssue> {
    let prefix = if standard { 'S' } else { 'M' };
    if rest.len() != 4 || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ValidationIssue::error(
            ValidationField::CruisingLevel,
            "invalid_metric_level",
            format!("Metric level must be '{prefix}' followed by 4 digits (e.g. {prefix}0230)."),
        ));
    }
    let val = rest.parse::<u16>().unwrap_or(u16::MAX);
    if val > 3048 {
        return Err(ValidationIssue::error(
            ValidationField::CruisingLevel,
            "metric_level_out_of_range",
            format!("Metric level must be between {prefix}0000 and {prefix}3048."),
        ));
    }
    if standard {
        Ok(CruisingLevel::StandardMetricTens(val))
    } else {
        Ok(CruisingLevel::MetricTens(val))
    }
}
