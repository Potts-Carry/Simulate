//! Sub-parsers for ICAO Item 15 coordinates, crossing radials, speed/level changes, cruise climbs, and `STAY` tokens.

use crate::error::{ValidationField, ValidationIssue};
use crate::icao::location::valid_lat_lon_parts;
use crate::icao::route::RouteToken;
use crate::icao::speed_level::{CruisingLevel, CruisingSpeed};

/// Parses `C/<point>/<speed><lower><upper|PLUS>` cruise climb tokens.
pub(super) fn try_parse_cruise_climb(s: &str) -> Result<Option<RouteToken>, ValidationIssue> {
    let Some(rest) = s.strip_prefix("C/") else {
        return Ok(None);
    };
    let Some((point_str, spec)) = rest.rsplit_once('/') else {
        return Err(route_err(
            "invalid_cruise_climb",
            format!("Cruise climb '{s}' must use C/<point>/<speed><lower><upper|PLUS>."),
        ));
    };
    let point = RouteToken::parse(point_str)?;
    if !is_valid_change_point(&point) {
        return Err(route_err(
            "invalid_cruise_climb_point",
            format!(
                "Cruise climb point '{point_str}' must be a fix, coordinate, FRD, or crossing radials."
            ),
        ));
    }
    let Some(slen) = speed_prefix_len(spec) else {
        return Err(route_err(
            "invalid_cruise_climb_speed",
            format!("Cruise climb '{s}' is missing a valid speed prefix (Ndddd, Kdddd, or Mddd)."),
        ));
    };
    let (Some(speed_str), Some(levels_str)) = (spec.get(..slen), spec.get(slen..)) else {
        return Err(route_err(
            "invalid_cruise_climb",
            format!("Cruise climb '{s}' must include speed and level bounds."),
        ));
    };
    let speed = CruisingSpeed::parse(speed_str)?;
    let (lower_level, upper_level) = parse_climb_levels(s, levels_str)?;
    Ok(Some(RouteToken::CruiseClimb {
        point: Box::new(point),
        speed,
        lower_level,
        upper_level,
    }))
}

fn parse_climb_levels(
    full: &str,
    levels_str: &str,
) -> Result<(CruisingLevel, Option<CruisingLevel>), ValidationIssue> {
    if let Some(lower_str) = levels_str.strip_suffix("PLUS") {
        let lower = CruisingLevel::parse(lower_str)?;
        return Ok((lower, None));
    }
    let Some(llen) = level_prefix_len(levels_str) else {
        return Err(route_err(
            "invalid_cruise_climb_levels",
            format!("Cruise climb '{full}' must specify <lower><upper> or <lower>PLUS."),
        ));
    };
    let (Some(lower_str), Some(upper_str)) = (levels_str.get(..llen), levels_str.get(llen..))
    else {
        return Err(route_err(
            "invalid_cruise_climb_levels",
            format!("Cruise climb '{full}' must specify <lower><upper> or <lower>PLUS."),
        ));
    };
    if upper_str.is_empty() {
        return Err(route_err(
            "missing_cruise_climb_upper",
            format!("Cruise climb '{full}' must specify an upper level or PLUS."),
        ));
    }
    Ok((
        CruisingLevel::parse(lower_str)?,
        Some(CruisingLevel::parse(upper_str)?),
    ))
}

/// Parses `STAY1/0030`..`STAY9/2359` enroute delay/stay indicators.
pub(super) fn try_parse_stay(s: &str) -> Result<Option<RouteToken>, ValidationIssue> {
    let Some(rest) = s.strip_prefix("STAY") else {
        return Ok(None);
    };
    if !rest.contains('/') {
        return Ok(None);
    }
    let Some((idx_s, dur_s)) = rest.split_once('/') else {
        return Ok(None);
    };
    let index = match idx_s.as_bytes() {
        [b] if (b'1'..=b'9').contains(b) => b.saturating_sub(b'0'),
        _ => {
            return Err(route_err(
                "invalid_stay_index",
                format!(
                    "STAY indicator '{s}' must use an index between 1 and 9 (e.g. STAY1/0030)."
                ),
            ));
        }
    };
    if dur_s.len() != 4 || !dur_s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(route_err(
            "invalid_stay_duration",
            format!("STAY duration in '{s}' must be 4-digit HHMM (0001..=2359)."),
        ));
    }
    let hh = dur_s
        .get(0..2)
        .and_then(|v| v.parse::<u8>().ok())
        .unwrap_or(99);
    let mm = dur_s
        .get(2..4)
        .and_then(|v| v.parse::<u8>().ok())
        .unwrap_or(99);
    if hh > 23 || mm > 59 || (hh == 0 && mm == 0) {
        return Err(route_err(
            "stay_duration_out_of_range",
            format!("STAY duration in '{s}' must be a non-zero time between 0001 and 2359."),
        ));
    }
    Ok(Some(RouteToken::Stay {
        index,
        duration_hhmm: dur_s.to_owned(),
    }))
}

/// Parses `<point>/<speed><level>` scanning `/` from the right so crossing radials stay intact.
pub(super) fn try_parse_speed_level_change(s: &str) -> Result<Option<RouteToken>, ValidationIssue> {
    if !s.contains('/') || parse_deg_min_latlon(s).is_some() || parse_crossing_radials(s).is_some()
    {
        return Ok(None);
    }
    let mut best_split: Option<(&str, &str)> = None;
    for (idx, _) in s.rmatch_indices('/') {
        let (Some(left), Some(right)) = (s.get(..idx), s.get(idx.saturating_add(1)..)) else {
            continue;
        };
        if looks_like_speed_level_suffix(right) {
            best_split = Some((left, right));
            break;
        }
    }
    let Some((left, right)) = best_split else {
        return check_incomplete_speed_level(s);
    };
    let point = RouteToken::parse(left)?;
    if !is_valid_change_point(&point) {
        return Err(route_err(
            "invalid_speed_level_point",
            format!(
                "Speed/level change point '{left}' must be a fix identifier, coordinate, FRD, or crossing radials."
            ),
        ));
    }
    let speed_len = speed_prefix_len(right).unwrap_or(5);
    let (Some(speed_str), Some(level_str)) = (right.get(..speed_len), right.get(speed_len..))
    else {
        return Err(route_err(
            "incomplete_speed_level_change",
            format!(
                "Speed/level change '{s}' must include both speed and level (e.g. MSN/N0150A095)."
            ),
        ));
    };
    if level_str.is_empty() {
        return Err(route_err(
            "missing_level_in_change",
            format!(
                "Speed/level change '{s}' must include both speed and level even when only speed changes."
            ),
        ));
    }
    Ok(Some(RouteToken::SpeedLevelChange {
        point: Box::new(point),
        speed: CruisingSpeed::parse(speed_str)?,
        level: CruisingLevel::parse(level_str)?,
    }))
}

const fn is_valid_change_point(point: &RouteToken) -> bool {
    matches!(
        point,
        RouteToken::Identifier(_)
            | RouteToken::LatLonDegMin { .. }
            | RouteToken::LatLonOptMin { .. }
            | RouteToken::LatLonDms { .. }
            | RouteToken::Frd(_)
            | RouteToken::CrossingRadials { .. }
    )
}

/// Length of the speed at the start of `<speed><level>`.
///
/// A speed in knots may have three digits when a letter starts the level. Digits alone are read as
/// four of speed and three of level, the only way to tell them apart.
fn speed_prefix_len(right: &str) -> Option<usize> {
    let unit_len = usize::from(right.starts_with(['N', 'K', 'M']));
    let number = right.get(unit_len..)?;
    let digits = number.bytes().take_while(u8::is_ascii_digit).count();
    let level = number.get(digits..)?;
    let digits = match right.as_bytes().first()? {
        b'M' if digits >= 3 => 3,
        b'M' => return None,
        _ if digits >= 4 => 4,
        b'K' => return None,
        _ if digits == 3 && level.starts_with(['A', 'F', 'M', 'S', 'V']) => 3,
        _ => return None,
    };
    Some(unit_len.saturating_add(digits))
}

fn level_prefix_len(s: &str) -> Option<usize> {
    if s.starts_with("VFR/")
        && s.get(4..7)
            .is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()))
    {
        return Some(7);
    }
    if s.starts_with("VFR") {
        return Some(3);
    }
    if s.starts_with(['A', 'F'])
        && s.get(1..4)
            .is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()))
    {
        return Some(4);
    }
    if s.starts_with(['M', 'S'])
        && s.get(1..5)
            .is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()))
    {
        return Some(5);
    }
    None
}

fn looks_like_speed_level_suffix(right: &str) -> bool {
    let Some(slen) = speed_prefix_len(right) else {
        return false;
    };
    let rest = right.get(slen..).unwrap_or("");
    rest.starts_with(['A', 'F', 'M', 'S', 'V'])
        || (rest.len() == 3 && rest.bytes().all(|b| b.is_ascii_digit()))
}

fn check_incomplete_speed_level(s: &str) -> Result<Option<RouteToken>, ValidationIssue> {
    let Some((_left, right)) = s.rsplit_once('/') else {
        return Ok(None);
    };
    if speed_prefix_len(right).is_some()
        || CruisingLevel::parse(right).is_ok()
        || (right.starts_with(['N', 'M', 'K']) && right.len() >= 2)
    {
        return Err(route_err(
            "incomplete_speed_level_change",
            format!(
                "Speed/level change '{s}' must include both speed and level (e.g. MSN/N0150A095)."
            ),
        ));
    }
    Ok(None)
}

/// Parses crossing radials `<fix1><radial1>/<fix2><radial2>` or `<fix1><radial1>*<fix2><radial2>`.
pub(super) fn parse_crossing_radials(s: &str) -> Option<(String, u16, String, u16, char)> {
    let (left, right, separator) = if let Some((l, r)) = s.split_once('/') {
        (l, r, '/')
    } else if let Some((l, r)) = s.split_once('*') {
        (l, r, '*')
    } else {
        return None;
    };
    if right.contains(['/', '*']) {
        return None;
    }
    let (fix1, radial1) = parse_fix_radial(left)?;
    let (fix2, radial2) = parse_fix_radial(right)?;
    Some((fix1, radial1, fix2, radial2, separator))
}

fn parse_fix_radial(side: &str) -> Option<(String, u16)> {
    if !side.is_ascii() || !side.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let split = side.len().checked_sub(3)?;
    if !(2..=5).contains(&split) {
        return None;
    }
    let fix = side.get(..split)?;
    let rad_s = side.get(split..)?;
    if !fix.bytes().any(|b| b.is_ascii_alphabetic()) || !rad_s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let rad = rad_s.parse::<u16>().ok()?;
    (1..=360).contains(&rad).then(|| (fix.to_owned(), rad))
}

/// Parses 15-character DMS lat/lon `DDMMSS[N|S]DDDMMSS[E|W]`.
#[must_use]
pub fn parse_dms_latlon(s: &str) -> Option<()> {
    if s.len() != 15 || !s.is_ascii() {
        return None;
    }
    let bytes = s.as_bytes();
    let lat_hemi = *bytes.get(6)?;
    let lon_hemi = *bytes.get(14)?;
    if !matches!(lat_hemi, b'N' | b'S') || !matches!(lon_hemi, b'E' | b'W') {
        return None;
    }
    let lat_deg_s = s.get(0..2)?;
    let lat_min_s = s.get(2..4)?;
    let lat_sec_s = s.get(4..6)?;
    let lon_deg_s = s.get(7..10)?;
    let lon_min_s = s.get(10..12)?;
    let lon_sec_s = s.get(12..14)?;
    if !valid_lat_lon_parts(
        lat_deg_s, lat_min_s, lat_hemi, lon_deg_s, lon_min_s, lon_hemi,
    ) {
        return None;
    }
    if !lat_sec_s.bytes().all(|b| b.is_ascii_digit())
        || !lon_sec_s.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let lat_deg = lat_deg_s.parse::<u16>().ok()?;
    let lat_sec = lat_sec_s.parse::<u16>().ok()?;
    let lon_deg = lon_deg_s.parse::<u16>().ok()?;
    let lon_sec = lon_sec_s.parse::<u16>().ok()?;
    let lat_ok = (lat_deg < 90 && lat_sec <= 59) || (lat_deg == 90 && lat_sec == 0);
    let lon_ok = (lon_deg < 180 && lon_sec <= 59) || (lon_deg == 180 && lon_sec == 0);
    (lat_ok && lon_ok).then_some(())
}

/// Parses 8–12 character degrees-and-minutes lat/lon `aabb(A)(/)(c)ccdd(B)` (audit A-09).
/// Defaults omitted latitude hemisphere to `N` and omitted longitude hemisphere to `W`.
#[must_use]
pub fn parse_deg_min_latlon(s: &str) -> Option<String> {
    if !(8..=12).contains(&s.len()) || !s.is_ascii() {
        return None;
    }
    let (lat_part, lon_part, has_slash) = if let Some((l, r)) = s.split_once('/') {
        (l, r, true)
    } else {
        let split = if s.get(4..5).is_some_and(|c| c == "N" || c == "S") {
            5
        } else {
            4
        };
        (s.get(..split)?, s.get(split..)?, false)
    };
    let (lat_deg_s, lat_min_s, lat_h) = parse_deg_min_lat(lat_part)?;
    let (lon_deg_s, lon_min_s, lon_h) = parse_deg_min_lon(lon_part)?;
    if !valid_lat_lon_parts(lat_deg_s, lat_min_s, lat_h, lon_deg_s, lon_min_s, lon_h) {
        return None;
    }
    let (lat_c, lon_c) = (lat_h as char, lon_h as char);
    if has_slash {
        Some(format!(
            "{lat_deg_s}{lat_min_s}{lat_c}/{lon_deg_s}{lon_min_s}{lon_c}"
        ))
    } else {
        Some(format!(
            "{lat_deg_s}{lat_min_s}{lat_c}{lon_deg_s}{lon_min_s}{lon_c}"
        ))
    }
}

fn parse_deg_min_lat(part: &str) -> Option<(&str, &str, u8)> {
    match part.len() {
        4 if part.bytes().all(|b| b.is_ascii_digit()) => {
            Some((part.get(0..2)?, part.get(2..4)?, b'N'))
        }
        5 => {
            let h = *part.as_bytes().get(4)?;
            let nums = part.get(0..4)?;
            if nums.bytes().all(|b| b.is_ascii_digit()) && matches!(h, b'N' | b'S') {
                Some((part.get(0..2)?, part.get(2..4)?, h))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn parse_deg_min_lon(part: &str) -> Option<(&str, &str, u8)> {
    let last = *part.as_bytes().last()?;
    let (digits, hemi) = if matches!(last, b'E' | b'W') {
        (part.get(..part.len().saturating_sub(1))?, last)
    } else {
        (part, b'W')
    };
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match digits.len() {
        4 => Some((digits.get(0..2)?, digits.get(2..4)?, hemi)),
        5 => Some((digits.get(0..3)?, digits.get(3..5)?, hemi)),
        _ => None,
    }
}

/// Parses 7–11 character `aa(bb)Accc(dd)B` (audit A-10), preserving presence/absence of minutes.
#[must_use]
pub fn parse_opt_min_latlon(s: &str) -> Option<()> {
    if !(7..=11).contains(&s.len()) || !s.is_ascii() || s.contains('/') {
        return None;
    }
    let lat_hemi_idx = s.find(['N', 'S'])?;
    if lat_hemi_idx != 2 && lat_hemi_idx != 4 {
        return None;
    }
    let lat_hemi = *s.as_bytes().get(lat_hemi_idx)?;
    let lat_digits = s.get(..lat_hemi_idx)?;
    let lon_part = s.get(lat_hemi_idx.saturating_add(1)..)?;
    let lon_hemi = *lon_part.as_bytes().last()?;
    if !matches!(lon_hemi, b'E' | b'W') {
        return None;
    }
    let lon_digits = lon_part.get(..lon_part.len().saturating_sub(1))?;
    if lon_digits.len() != 3 && lon_digits.len() != 5 {
        return None;
    }
    let lat_deg_s = lat_digits.get(0..2)?;
    let lat_min_s = lat_digits.get(2..4).unwrap_or("00");
    let lon_deg_s = lon_digits.get(0..3)?;
    let lon_min_s = lon_digits.get(3..5).unwrap_or("00");
    valid_lat_lon_parts(
        lat_deg_s, lat_min_s, lat_hemi, lon_deg_s, lon_min_s, lon_hemi,
    )
    .then_some(())
}

fn route_err(code: &'static str, msg: impl Into<String>) -> ValidationIssue {
    ValidationIssue::error(ValidationField::Route, code, msg)
}
