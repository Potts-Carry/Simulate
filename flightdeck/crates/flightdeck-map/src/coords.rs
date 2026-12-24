//! Coordinate formats a pilot can read or copy: decimal degrees, degrees and minutes, degrees
//! minutes and seconds, and MGRS grid references of three precisions.
//!
//! Every client shows and copies the strings this module returns, so one position reads the same
//! on the map, in the route and in a briefing.

use geoconvert::{LatLon, Mgrs};
use serde::{Deserialize, Serialize};

/// Half-width of the band around the equator whose grid reference is taken just north of it.
///
/// The UTM hemisphere of a latitude of zero depends on the sign of the zero, and `geoconvert`
/// panics on one sign and answers a square a kilometre away on the other. The band is 0.1 mm.
const EQUATOR_BAND_DEG: f64 = 1e-9;

const HUNDREDTHS_PER_DEGREE: u64 = 100;
const HUNDREDTH_MINUTES_PER_DEGREE: u64 = 6_000;
const SECONDS_PER_DEGREE: u64 = 3_600;

/// One way to write a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CoordinateFormat {
    /// Decimal degrees to a hundredth (`40.42°N/105.52°W`).
    DecimalDegrees,
    /// Degrees and minutes to a hundredth (`40°25.38'N/105°31.16'W`).
    DegreesMinutes,
    /// Degrees, minutes and whole seconds (`40°25'23"N/105°31'09"W`).
    DegreesMinutesSeconds,
    /// MGRS square of 100 m (`13TDE559748`).
    Mgrs6Digit,
    /// MGRS square of 10 m (`13TDE55957483`).
    Mgrs8Digit,
    /// MGRS square of 1 m (`13TDE5595174832`).
    Mgrs10Digit,
}

impl CoordinateFormat {
    /// Every format, in the order a list shows them.
    pub const ALL: [Self; 6] = [
        Self::DecimalDegrees,
        Self::DegreesMinutes,
        Self::DegreesMinutesSeconds,
        Self::Mgrs6Digit,
        Self::Mgrs8Digit,
        Self::Mgrs10Digit,
    ];

    /// The format a position is shown in before the pilot asks for another.
    pub const DEFAULT: Self = Self::DegreesMinutes;

    /// Name shown beside a value in this format.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::DecimalDegrees => "DD.dd°",
            Self::DegreesMinutes => "DD°MM.mm",
            Self::DegreesMinutesSeconds => "DD°MM'SS\"",
            Self::Mgrs6Digit => "MGRS, 6-digit",
            Self::Mgrs8Digit => "MGRS, 8-digit",
            Self::Mgrs10Digit => "MGRS, 10-digit",
        }
    }
}

/// One position written in one format.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoordinateOption {
    /// The format of `value`.
    pub format: CoordinateFormat,
    /// Name of the format.
    pub title: String,
    /// The position, exactly as it is shown and copied.
    pub value: String,
    /// Whether this is the value to show until the pilot asks for the others.
    pub is_default: bool,
}

/// Wraps an east-positive longitude into `-180.0..180.0`.
#[must_use]
pub fn normalize_longitude_deg(lon_deg: f64) -> f64 {
    let wrapped = (lon_deg + 180.0).rem_euclid(360.0) - 180.0;
    // `rem_euclid` rounds up to the modulus for a tiny negative input.
    if wrapped >= 180.0 { -180.0 } else { wrapped }
}

/// Writes a position in every format that applies to it, in display order.
///
/// Returns nothing when the position is not on the globe: a non-finite value or a latitude beyond
/// a pole. MGRS is a grid of the Earth, so other bodies get the three angular formats only, and near
/// the poles of the Earth it is written in ten digits only.
#[must_use]
pub fn format_coordinate_options(
    lat_deg: f64,
    lon_deg: f64,
    is_earth: bool,
) -> Vec<CoordinateOption> {
    if !(-90.0..=90.0).contains(&lat_deg) || !lon_deg.is_finite() {
        return Vec::new();
    }
    let lon_deg = normalize_longitude_deg(lon_deg);
    CoordinateFormat::ALL
        .into_iter()
        .filter_map(|format| {
            let value = match format {
                CoordinateFormat::DecimalDegrees => angular(lat_deg, lon_deg, decimal_degrees),
                CoordinateFormat::DegreesMinutes => angular(lat_deg, lon_deg, degrees_minutes),
                CoordinateFormat::DegreesMinutesSeconds => {
                    angular(lat_deg, lon_deg, degrees_minutes_seconds)
                }
                CoordinateFormat::Mgrs6Digit => mgrs(lat_deg, lon_deg, 3, is_earth)?,
                CoordinateFormat::Mgrs8Digit => mgrs(lat_deg, lon_deg, 4, is_earth)?,
                CoordinateFormat::Mgrs10Digit => mgrs(lat_deg, lon_deg, 5, is_earth)?,
            };
            Some(CoordinateOption {
                format,
                title: format.title().to_owned(),
                value,
                is_default: format == CoordinateFormat::DEFAULT,
            })
        })
        .collect()
}

/// Writes a position in the default format, or `None` when it is not on the globe.
#[must_use]
pub fn format_coordinate(lat_deg: f64, lon_deg: f64) -> Option<String> {
    format_coordinate_options(lat_deg, lon_deg, false)
        .into_iter()
        .find(|option| option.is_default)
        .map(|option| option.value)
}

/// Reads an MGRS reference of the Earth as the centre of its square, in degrees of latitude and
/// longitude. Spaces between its parts are allowed.
///
/// Takes the precisions [`format_coordinate_options`] writes. Near a pole a reference has no zone
/// number, and one of fewer than ten digits can also be a point on a radial: `BAL180020` is 20 NM
/// from the navaid BAL on its radial 180, half a world from the square of that name. Pilots mean
/// the point, so such a square is read only when its letters stand apart as `B AL 180 020`.
#[must_use]
pub fn parse_mgrs(raw: &str) -> Option<(f64, f64)> {
    let text = raw
        .split_whitespace()
        .collect::<String>()
        .to_ascii_uppercase();
    let zone_len = text.bytes().take_while(u8::is_ascii_digit).count();
    let (zone, square) = text.split_at_checked(zone_len)?;
    let (letters, digits) = square.split_at_checked(3)?;
    let is_unmistakable = !zone.is_empty()
        || digits.len() == 10
        || raw.split_whitespace().map(str::len).take(2).eq([1, 2]);
    // `geoconvert` also reads a reference with parts missing, and overflows on a very long one.
    let is_whole = zone.len() <= 2
        && letters.bytes().all(|b| b.is_ascii_uppercase())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && matches!(digits.len(), 6 | 8 | 10);
    if !is_whole || !is_unmistakable {
        return None;
    }
    let centre = Mgrs::parse_str(&text).ok()?.to_latlon();
    let (lat_deg, lon_deg) = (centre.latitude(), centre.longitude());
    ((-90.0..=90.0).contains(&lat_deg) && lon_deg.is_finite())
        .then(|| (lat_deg, normalize_longitude_deg(lon_deg)))
}

/// Joins both axes. `write` returns the text of a magnitude and whether it rounded to zero, which
/// has no hemisphere of its own and reads as north or east.
fn angular(lat_deg: f64, lon_deg: f64, write: fn(f64) -> (String, bool)) -> String {
    let (lat, lat_zero) = write(lat_deg.abs());
    let (lon, lon_zero) = write(lon_deg.abs());
    let ns = if lat_deg < 0.0 && !lat_zero { 'S' } else { 'N' };
    let ew = if lon_deg < 0.0 && !lon_zero { 'W' } else { 'E' };
    format!("{lat}{ns}/{lon}{ew}")
}

/// Rounds a magnitude to whole counts of the smallest unit shown, so a carry into the next unit
/// is ordinary division and `60` can never appear.
fn counts(magnitude_deg: f64, per_degree: u64) -> u64 {
    (magnitude_deg * per_degree as f64).round() as u64
}

fn decimal_degrees(magnitude_deg: f64) -> (String, bool) {
    let n = counts(magnitude_deg, HUNDREDTHS_PER_DEGREE);
    (format!("{}.{:02}°", n / 100, n % 100), n == 0)
}

fn degrees_minutes(magnitude_deg: f64) -> (String, bool) {
    let n = counts(magnitude_deg, HUNDREDTH_MINUTES_PER_DEGREE);
    let minutes = n % HUNDREDTH_MINUTES_PER_DEGREE;
    let text = format!(
        "{}°{:02}.{:02}'",
        n / HUNDREDTH_MINUTES_PER_DEGREE,
        minutes / 100,
        minutes % 100
    );
    (text, n == 0)
}

fn degrees_minutes_seconds(magnitude_deg: f64) -> (String, bool) {
    let n = counts(magnitude_deg, SECONDS_PER_DEGREE);
    let seconds = n % SECONDS_PER_DEGREE;
    let text = format!(
        "{}°{:02}'{:02}\"",
        n / SECONDS_PER_DEGREE,
        seconds / 60,
        seconds % 60
    );
    (text, n == 0)
}

/// Grid reference truncated to `digits` per axis; UPS squares stand in for UTM near the poles, where
/// only the longest is written because a shorter one can be read as a point on a radial.
fn mgrs(lat_deg: f64, lon_deg: f64, digits: i32, is_earth: bool) -> Option<String> {
    if !is_earth {
        return None;
    }
    let lat_deg = if lat_deg.abs() < EQUATOR_BAND_DEG {
        EQUATOR_BAND_DEG
    } else {
        lat_deg
    };
    let position = LatLon::create(lat_deg, lon_deg).ok()?;
    let reference = position.to_mgrs(digits).to_string();
    let has_zone = reference.starts_with(|first: char| first.is_ascii_digit());
    (has_zone || digits == 5).then_some(reference)
}

#[cfg(test)]
mod tests;
