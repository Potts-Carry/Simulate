//! Coordinate parsing helpers for ICAO NOTAM Item E fallback geometry extraction.

use crate::NmsLatLon;

fn strip_dms_symbols(raw: &str) -> String {
    raw.trim()
        .trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ';' | ':' | '.'))
        .chars()
        .filter(|c| !matches!(c, '°' | '\'' | '"' | '′' | '″'))
        .collect()
}

fn parse_dms_number(raw: &str, degree_digits: usize) -> Option<f64> {
    let (int_part, frac_opt) = match raw.split_once('.') {
        Some((i, f)) => {
            if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (i, Some(f))
        }
        None => (raw, None),
    };
    if !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let deg: f64 = int_part.get(..degree_digits)?.parse().ok()?;
    let rest = int_part.get(degree_digits..)?;
    let frac: f64 = match frac_opt {
        Some(f) => format!("0.{f}").parse().ok()?,
        None => 0.0,
    };
    let (minutes, seconds): (f64, f64) = match rest.len() {
        2 => (rest.parse::<f64>().ok()? + frac, 0.0),
        4 => {
            let m: f64 = rest.get(..2)?.parse().ok()?;
            let s: f64 = rest.get(2..)?.parse().ok()?;
            (m, s + frac)
        }
        _ => return None,
    };
    if minutes >= 60.0 || seconds >= 60.0 {
        return None;
    }
    let value = deg + minutes / 60.0 + seconds / 3600.0;
    let max_deg = if degree_digits == 2 { 90.0 } else { 180.0 };
    (value <= max_deg).then_some(value)
}

fn split_hemi(cleaned: &str, pos: char, neg: char) -> Option<(&str, f64)> {
    let first = cleaned.chars().next()?;
    let last = cleaned.chars().last()?;
    if first == pos || first == neg {
        let rest = cleaned.get(first.len_utf8()..)?;
        if rest.is_empty() || rest.contains(pos) || rest.contains(neg) {
            return None;
        }
        return Some((rest, if first == neg { -1.0 } else { 1.0 }));
    }
    if last == pos || last == neg {
        let body_len = cleaned.len().checked_sub(last.len_utf8())?;
        let rest = cleaned.get(..body_len)?;
        if rest.is_empty() || rest.contains(pos) || rest.contains(neg) {
            return None;
        }
        return Some((rest, if last == neg { -1.0 } else { 1.0 }));
    }
    None
}

fn valid_lat_lon(lat: f64, lon: f64) -> Option<NmsLatLon> {
    let ok = lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0;
    ok.then_some(NmsLatLon { lat, lon })
}

fn parse_lat_part(raw: &str) -> Option<f64> {
    let cleaned = strip_dms_symbols(raw);
    let (digits, sign) = split_hemi(&cleaned, 'N', 'S')?;
    let lat = sign * parse_dms_number(digits, 2)?;
    (lat.abs() <= 90.0).then_some(lat)
}

fn parse_lon_part(raw: &str) -> Option<f64> {
    let cleaned = strip_dms_symbols(raw);
    let (digits, sign) = split_hemi(&cleaned, 'E', 'W')?;
    let int_len = digits
        .split_once('.')
        .map_or(digits.len(), |(i, _)| i.len());
    let mag = parse_dms_number(digits, 3).or_else(|| {
        if int_len == 6 {
            parse_dms_number(digits, 2)
        } else {
            None
        }
    })?;
    let lon = sign * mag;
    (lon.abs() <= 180.0).then_some(lon)
}

/// Parses a single-token position in any common ICAO/FAA NOTAM format.
pub(super) fn parse_position(token: &str) -> Option<NmsLatLon> {
    let upper = token.trim().to_ascii_uppercase();
    let trimmed = upper.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ';' | ':' | '.'));
    if trimmed.is_empty() {
        return None;
    }
    if let Some((l, r)) = trimmed.split_once('/') {
        return valid_lat_lon(parse_lat_part(l)?, parse_lon_part(r)?);
    }
    let clean = strip_dms_symbols(trimmed);
    if clean.starts_with(['N', 'S']) {
        let split = clean.get(1..)?.find(['E', 'W'])?.saturating_add(1);
        let lat = parse_lat_part(clean.get(..split)?)?;
        let lon = parse_lon_part(clean.get(split..)?)?;
        return valid_lat_lon(lat, lon);
    }
    let split = clean.find(['N', 'S'])?;
    if split == 0 {
        return None;
    }
    let after_lat = split.saturating_add(1);
    let lat = parse_lat_part(clean.get(..after_lat)?)?;
    let lon = parse_lon_part(clean.get(after_lat..)?)?;
    valid_lat_lon(lat, lon)
}

/// Parses a two-token space-separated coordinate pair (`512000N 0001000W` or `N512000 W0001000`).
pub(super) fn parse_position_pair(first: &str, second: &str) -> Option<NmsLatLon> {
    valid_lat_lon(parse_lat_part(first)?, parse_lon_part(second)?)
}
