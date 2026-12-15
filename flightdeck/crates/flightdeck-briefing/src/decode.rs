//! Deterministic METAR/TAF and FAA NOTAM plain-English decoder.

use crate::models::{BriefingAttentionItem, BriefingHazardCategory, BriefingSeverity};
use serde::{Deserialize, Serialize};

/// Single key/value decoded aviation briefing attribute.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BriefingDecodedField {
    /// Human-readable field label (`Wind`, `Visibility`, `Ceiling`, ...).
    pub label: String,
    /// Decoded plain-English value (`Calm`, `2 SM`, `300 ft AGL`, ...).
    pub value: String,
}

/// Decodes a `BriefingAttentionItem` into plain English and structured fields.
#[must_use]
pub fn decode_briefing_item(
    item: &BriefingAttentionItem,
    along_track_nm: Option<f64>,
    cross_track_nm: Option<f64>,
) -> (String, Vec<BriefingDecodedField>) {
    let mut fields = collect_metadata_fields(item, along_track_nm, cross_track_nm);
    match item.category {
        BriefingHazardCategory::Metar | BriefingHazardCategory::Taf => {
            let decoded = decode_metar_or_taf(item, &mut fields);
            (decoded, fields)
        }
        _ => {
            let decoded = decode_notam_or_advisory(item);
            (decoded, fields)
        }
    }
}

fn push_field(fields: &mut Vec<BriefingDecodedField>, label: &str, value: String) {
    let trimmed = value.trim();
    if !trimmed.is_empty() {
        fields.push(BriefingDecodedField {
            label: label.to_owned(),
            value: trimmed.to_owned(),
        });
    }
}

fn collect_metadata_fields(
    item: &BriefingAttentionItem,
    along_track_nm: Option<f64>,
    cross_track_nm: Option<f64>,
) -> Vec<BriefingDecodedField> {
    let mut fields = Vec::new();
    push_field(&mut fields, "Category", category_label(item.category).to_owned());
    push_field(&mut fields, "Severity", severity_label(item.severity).to_owned());
    if !item.code.is_empty() {
        push_field(&mut fields, "Location", item.code.clone());
    }
    if let Some(fcat) = &item.flight_category {
        push_field(&mut fields, "Flight Category", fcat.clone());
    }
    if let Some(alt) = &item.altitude_label {
        push_field(&mut fields, "Altitude", alt.clone());
    }
    if let Some(eff) = &item.effective
        && let Some(window) = format_effective_window(eff.start, eff.end)
    {
        push_field(&mut fields, "Effective", window);
    }
    if let Some(passing) = &item.passing {
        let text = passing.summary.clone().unwrap_or_else(|| {
            match (
                format_utc_short(passing.earliest),
                format_utc_short(passing.latest),
            ) {
                (Some(a), Some(b)) => format!("{a} – {b}"),
                _ => "Crosses planned route".to_owned(),
            }
        });
        push_field(&mut fields, "Route Crossing", text);
    }
    if let Some(along) = along_track_nm {
        let xtk = cross_track_nm
            .map(|c| format!(", {c:.1} NM off track"))
            .unwrap_or_default();
        push_field(&mut fields, "Route Position", format!("{along:.1} NM from dep{xtk}"));
    }
    fields
}

const fn category_label(cat: BriefingHazardCategory) -> &'static str {
    match cat {
        BriefingHazardCategory::ClosedUnsafeNotam => "Closed / Unsafe NOTAM",
        BriefingHazardCategory::Tfr => "Temporary Flight Restriction",
        BriefingHazardCategory::WeatherAdvisory => "Weather Advisory",
        BriefingHazardCategory::Metar => "Surface Observation (METAR)",
        BriefingHazardCategory::Taf => "Terminal Forecast (TAF)",
        BriefingHazardCategory::Pirep => "Pilot Report (PIREP)",
        BriefingHazardCategory::Notam => "NOTAM",
        BriefingHazardCategory::Unclassified => "Briefing Notice",
    }
}

const fn severity_label(sev: BriefingSeverity) -> &'static str {
    match sev {
        BriefingSeverity::Warning => "WARNING",
        BriefingSeverity::Caution => "CAUTION",
        BriefingSeverity::Advisory => "ADVISORY",
        BriefingSeverity::Info => "INFO",
    }
}

fn decode_metar_or_taf(
    item: &BriefingAttentionItem,
    fields: &mut Vec<BriefingDecodedField>,
) -> String {
    let source = if !item.encoded_text.trim().is_empty() {
        item.encoded_text.trim()
    } else if !item.plain_text.trim().is_empty() {
        item.plain_text.trim()
    } else {
        item.summary.trim()
    };
    let head = source.split(" RMK ").next().unwrap_or(source);
    let tokens: Vec<&str> = head.split_whitespace().collect();

    let mut clauses = Vec::new();
    if let Some(obs) = tokens.iter().find_map(|t| parse_obs_time(t)) {
        push_field(fields, "Observed", obs.clone());
        clauses.push(format!("Observed {obs}"));
    }
    if let Some(wind) = tokens.iter().find_map(|t| parse_wind_token(t)) {
        push_field(fields, "Wind", wind.clone());
        clauses.push(format!("Wind: {wind}"));
    }
    if let Some(vis) = parse_visibility(&tokens) {
        push_field(fields, "Visibility", vis.clone());
        clauses.push(format!("Visibility: {vis}"));
    }
    let wx = parse_present_weather(&tokens);
    if !wx.is_empty() {
        let joined = wx.join(", ");
        push_field(fields, "Weather", joined.clone());
        clauses.push(format!("Weather: {joined}"));
    }
    if let Some((sky, ceiling)) = parse_sky_and_ceiling(&tokens) {
        push_field(fields, "Sky / Clouds", sky.clone());
        if let Some(ceil) = ceiling {
            push_field(fields, "Ceiling", ceil);
        }
        clauses.push(format!("Sky: {sky}"));
    }
    if let Some(temps) = tokens.iter().find_map(|t| parse_temp_dew(t)) {
        push_field(fields, "Temp / Dewpoint", temps.clone());
        clauses.push(format!("Temp/Dew: {temps}"));
    }
    if let Some(altim) = tokens.iter().find_map(|t| parse_altimeter(t)) {
        push_field(fields, "Altimeter", altim.clone());
        clauses.push(format!("Altimeter: {altim}"));
    }

    if !item.plain_text.trim().is_empty()
        && item.plain_text.trim() != item.encoded_text.trim()
    {
        return item.plain_text.trim().to_owned();
    }
    if !clauses.is_empty() {
        return format!("{}.", clauses.join("; "));
    }
    source.to_owned()
}

fn parse_obs_time(tok: &str) -> Option<String> {
    let bytes = tok.as_bytes();
    if bytes.len() != 7 || bytes.get(6) != Some(&b'Z') {
        return None;
    }
    let digits = tok.get(0..6)?;
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let day = tok.get(0..2)?;
    let hr = tok.get(2..4)?;
    let min = tok.get(4..6)?;
    Some(format!("Day {day}, {hr}:{min}Z"))
}

fn parse_wind_token(tok: &str) -> Option<String> {
    if !tok.ends_with("KT") {
        return None;
    }
    let body = tok.strip_suffix("KT")?;
    if body == "00000" {
        return Some("Calm".to_owned());
    }
    if let Some(rest) = body.strip_prefix("VRB") {
        return format_wind_speed("Variable", rest);
    }
    if body.len() >= 5 {
        let dir = body.get(0..3)?;
        let rest = body.get(3..)?;
        if dir.chars().all(|c| c.is_ascii_digit()) {
            return format_wind_speed(&format!("{dir}°"), rest);
        }
    }
    None
}

fn format_wind_speed(dir_label: &str, speed_part: &str) -> Option<String> {
    if let Some((spd_str, gust_str)) = speed_part.split_once('G') {
        let spd = spd_str.parse::<u16>().ok()?;
        let gust = gust_str.parse::<u16>().ok()?;
        Some(format!("{dir_label} at {spd} kt, gusts {gust} kt"))
    } else {
        let spd = speed_part.parse::<u16>().ok()?;
        Some(format!("{dir_label} at {spd} kt"))
    }
}

fn parse_visibility(tokens: &[&str]) -> Option<String> {
    for (idx, &tok) in tokens.iter().enumerate() {
        if tok == "SM"
            && let Some(&prev) = tokens.get(idx.wrapping_sub(1))
        {
            return Some(format!("{prev} SM"));
        }
        if let Some(vis) = tok.strip_suffix("SM")
            && !vis.is_empty()
        {
            if vis == "P6" {
                return Some("> 6 SM".to_owned());
            }
            if vis == "M1/4" {
                return Some("< 1/4 SM".to_owned());
            }
            if idx > 0
                && let Some(&prev) = tokens.get(idx.wrapping_sub(1))
                && prev.chars().all(|c| c.is_ascii_digit())
                && vis.contains('/')
            {
                return Some(format!("{prev} {vis} SM"));
            }
            return Some(format!("{vis} SM"));
        }
    }
    None
}

fn parse_present_weather(tokens: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for &tok in tokens {
        let desc = match tok {
            "-RA" => Some("Light Rain"),
            "RA" => Some("Rain"),
            "+RA" => Some("Heavy Rain"),
            "-SHRA" => Some("Light Rain Showers"),
            "SHRA" => Some("Rain Showers"),
            "+SHRA" => Some("Heavy Rain Showers"),
            "-DZ" | "DZ" => Some("Drizzle"),
            "-SN" => Some("Light Snow"),
            "SN" => Some("Snow"),
            "+SN" => Some("Heavy Snow"),
            "-FZRA" | "FZRA" | "+FZRA" => Some("Freezing Rain"),
            "-FZDZ" | "FZDZ" => Some("Freezing Drizzle"),
            "TS" | "VCTS" => Some("Thunderstorm"),
            "-TSRA" | "TSRA" | "+TSRA" => Some("Thunderstorm & Rain"),
            "BR" => Some("Mist"),
            "FG" | "BCFG" | "PRFG" | "FZFG" => Some("Fog"),
            "HZ" => Some("Haze"),
            "FU" => Some("Smoke"),
            "SQ" => Some("Squalls"),
            _ => None,
        };
        if let Some(label) = desc {
            out.push(label.to_owned());
        }
    }
    out
}

fn parse_sky_and_ceiling(tokens: &[&str]) -> Option<(String, Option<String>)> {
    let mut layers = Vec::new();
    let mut ceiling_ft: Option<u32> = None;
    for &tok in tokens {
        if matches!(tok, "CLR" | "SKC") {
            return Some(("Clear".to_owned(), None));
        }
        let prefixes: [(&str, &str, bool); 5] = [
            ("FEW", "Few", false),
            ("SCT", "Scattered", false),
            ("BKN", "Broken", true),
            ("OVC", "Overcast", true),
            ("VV", "Indefinite Ceiling", true),
        ];
        for (code, name, is_ceil) in prefixes {
            if let Some(rest) = tok.strip_prefix(code)
                && rest.len() >= 3
                && let Some(digits) = rest.get(0..3)
                && let Ok(hundreds) = digits.parse::<u32>()
            {
                let alt_ft = hundreds.saturating_mul(100);
                layers.push(format!("{name} {alt_ft} ft"));
                if is_ceil && ceiling_ft.is_none_or(|c| alt_ft < c) {
                    ceiling_ft = Some(alt_ft);
                }
            }
        }
    }
    if layers.is_empty() {
        return None;
    }
    let ceil_str = ceiling_ft.map(|c| format!("{c} ft AGL"));
    let summary = if let Some(c) = ceiling_ft {
        format!("{} (Ceiling {c} ft AGL)", layers.join(", "))
    } else {
        layers.join(", ")
    };
    Some((summary, ceil_str))
}

fn parse_temp_dew(tok: &str) -> Option<String> {
    let (t_raw, d_raw) = tok.split_once('/')?;
    if t_raw.is_empty() || d_raw.is_empty() {
        return None;
    }
    let t = parse_signed_celsius(t_raw)?;
    let d = parse_signed_celsius(d_raw)?;
    let spread = t.saturating_sub(d);
    if spread <= 2 {
        Some(format!("{t}°C / {d}°C ({spread}°C spread)"))
    } else {
        Some(format!("{t}°C / {d}°C"))
    }
}

fn parse_signed_celsius(raw: &str) -> Option<i16> {
    let (neg, digits) = if let Some(rest) = raw.strip_prefix('M') {
        (true, rest)
    } else {
        (false, raw)
    };
    if digits.len() != 2 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let val = digits.parse::<i16>().ok()?;
    Some(if neg { -val } else { val })
}

fn parse_altimeter(tok: &str) -> Option<String> {
    if let Some(rest) = tok.strip_prefix('A')
        && rest.len() == 4
        && let Ok(val) = rest.parse::<u16>()
    {
        return Some(format!("{}.{:02} inHg", val / 100, val % 100));
    }
    if let Some(rest) = tok.strip_prefix('Q')
        && rest.len() == 4
        && let Ok(val) = rest.parse::<u16>()
    {
        return Some(format!("{val} hPa"));
    }
    None
}

fn decode_notam_or_advisory(item: &BriefingAttentionItem) -> String {
    let plain = item.plain_text.trim();
    let encoded = item.encoded_text.trim();
    if !plain.is_empty() && plain != encoded {
        return expand_contractions(plain);
    }
    if !encoded.is_empty() {
        return expand_contractions(encoded);
    }
    item.summary.trim().to_owned()
}

fn expand_contractions(text: &str) -> String {
    let mut out = Vec::new();
    for tok in text.split_whitespace() {
        let no_lead = tok.trim_start_matches(['(', '[', '"', '\'']);
        let lead_len = tok.len().saturating_sub(no_lead.len());
        let lead = tok.get(0..lead_len).unwrap_or("");
        let core = no_lead.trim_end_matches([',', ';', '.', ')', ']', '"', '\'']);
        let trail = no_lead.get(core.len()..).unwrap_or("");
        let upper = core.to_ascii_uppercase();
        let replaced = match upper.as_str() {
            "RWY" => "Runway",
            "RWYS" => "Runways",
            "TWY" => "Taxiway",
            "TWYS" => "Taxiways",
            "CLSD" => "Closed",
            "U/S" | "US" => "Unserviceable",
            "OTS" => "Out of Service",
            "WIP" => "Work in Progress",
            "DLY" => "Daily",
            "PERM" => "Permanent",
            "BTN" => "Between",
            "EXC" => "Except",
            "WI" => "Within",
            "SFC" => "Surface",
            "LGT" => "Lighting",
            "LGTD" => "Lighted",
            "APCH" => "Approach",
            "OBST" => "Obstruction",
            "TDZ" => "Touchdown Zone",
            "ACT" => "Active",
            "UNL" => "Unlimited",
            "BLW" => "Below",
            "ABV" => "Above",
            "TIL" => "Until",
            "WEF" => "Effective",
            "XNG" => "Crossing",
            "MAINT" => "Maintenance",
            "UNAVBL" => "Unavailable",
            "AVBL" => "Available",
            "THR" => "Threshold",
            "DEP" => "Departure",
            "ARR" => "Arrival",
            _ => "",
        };
        if !replaced.is_empty() {
            out.push(format!("{lead}{replaced}{trail}"));
        } else {
            out.push(tok.to_owned());
        }
    }
    out.join(" ")
}

fn format_effective_window(start: Option<f64>, end: Option<f64>) -> Option<String> {
    match (start.and_then(format_utc_short), end.and_then(format_utc_short)) {
        (Some(a), Some(b)) => Some(format!("{a} – {b}")),
        (Some(a), None) => Some(format!("{a} – PERM")),
        (None, Some(b)) => Some(format!("Until {b}")),
        (None, None) => None,
    }
}

fn format_utc_short(epoch_secs: f64) -> Option<String> {
    if !epoch_secs.is_finite() || epoch_secs < 0.0 {
        return None;
    }
    let total = epoch_secs as u64;
    let days = (total / 86_400) as i64;
    let rem = total % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let (_y, month, day) = civil_from_days(days);
    let m_name = match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    };
    Some(format!("{m_name} {day:02} {hour:02}{min:02}Z", min = minute))
}

/// Howard Hinnant's civil-from-days algorithm in UTC.
const fn civil_from_days(days_since_unix_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_unix_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}
