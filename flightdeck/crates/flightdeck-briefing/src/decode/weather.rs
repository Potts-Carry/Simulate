//! Deterministic METAR and TAF meteorological token & period decoders.

use super::{BriefingDecodedField, DecodedAviationReport, push_field};

pub(super) fn decode_metar_report(
    raw_metar: &str,
    flight_category: Option<&str>,
) -> DecodedAviationReport {
    let source = raw_metar.trim();
    let head = source.split(" RMK ").next().unwrap_or(source);
    let tokens: Vec<&str> = head.split_whitespace().collect();

    let mut fields = Vec::new();
    let mut clauses = Vec::new();
    if let Some(fcat) = flight_category.map(str::trim).filter(|s| !s.is_empty()) {
        push_field(&mut fields, "Flight Category", fcat.to_ascii_uppercase());
    }
    if let Some(obs) = tokens.iter().find_map(|t| parse_obs_time(t)) {
        push_field(&mut fields, "Observed", obs.clone());
        clauses.push(format!("Observed {obs}"));
    }
    let body = decode_weather_clauses(&tokens, &mut fields, true);
    clauses.extend(body);

    let decoded_text = if clauses.is_empty() {
        source.to_owned()
    } else {
        format!("{}.", clauses.join("; "))
    };
    DecodedAviationReport {
        decoded_text,
        fields,
    }
}

pub(super) fn decode_taf_report(raw_taf: &str) -> DecodedAviationReport {
    let source = raw_taf.trim();
    let normalized = source.replace('\n', " ");
    let all_tokens: Vec<&str> = normalized.split_whitespace().collect();
    let mut fields = Vec::new();
    let mut header_end = 0usize;

    if let Some(obs) = all_tokens.iter().take(4).find_map(|t| parse_obs_time(t)) {
        push_field(&mut fields, "Issued", obs);
    }
    for (idx, &tok) in all_tokens.iter().take(6).enumerate() {
        if let Some(valid) = parse_valid_period(tok) {
            push_field(&mut fields, "Valid", valid);
            header_end = idx.wrapping_add(1);
            break;
        }
    }

    let body_tokens = all_tokens.get(header_end..).unwrap_or(&all_tokens);
    let periods = split_taf_periods(body_tokens);
    let mut period_summaries = Vec::new();
    for (label, toks) in periods {
        let mut dummy = Vec::new();
        let parts = decode_weather_clauses(&toks, &mut dummy, false);
        if !parts.is_empty() {
            let line = parts.join(", ");
            push_field(&mut fields, &label, line.clone());
            period_summaries.push(format!("{label}: {line}"));
        }
    }
    let decoded_text = if period_summaries.is_empty() {
        source.to_owned()
    } else {
        format!("{}.", period_summaries.join(" | "))
    };
    DecodedAviationReport {
        decoded_text,
        fields,
    }
}

fn split_taf_periods<'a>(tokens: &[&'a str]) -> Vec<(String, Vec<&'a str>)> {
    let mut groups: Vec<(String, Vec<&'a str>)> = Vec::new();
    let mut current_label = "At first".to_owned();
    let mut current_tokens: Vec<&'a str> = Vec::new();
    let mut idx = 0usize;

    while let Some(&tok) = tokens.get(idx) {
        if let Some(fm_label) = parse_fm_label(tok) {
            if !current_tokens.is_empty() {
                groups.push((current_label, current_tokens));
            }
            current_label = fm_label;
            current_tokens = Vec::new();
            idx = idx.wrapping_add(1);
            continue;
        }
        if matches!(tok, "TEMPO" | "BECMG" | "PROB30" | "PROB40") {
            if !current_tokens.is_empty() {
                groups.push((current_label, current_tokens));
            }
            let prefix = match tok {
                "TEMPO" => "At times",
                "BECMG" => "Becoming",
                "PROB30" => "30% chance",
                _ => "40% chance",
            };
            if let Some(&next_tok) = tokens.get(idx.wrapping_add(1))
                && let Some(short_win) = format_short_period(next_tok)
            {
                current_label = format!("{prefix} {short_win}");
                current_tokens = Vec::new();
                idx = idx.wrapping_add(2);
                continue;
            }
            current_label = prefix.to_owned();
            current_tokens = Vec::new();
            idx = idx.wrapping_add(1);
            continue;
        }
        current_tokens.push(tok);
        idx = idx.wrapping_add(1);
    }
    if !current_tokens.is_empty() {
        groups.push((current_label, current_tokens));
    }
    groups
}

fn decode_weather_clauses(
    tokens: &[&str],
    fields: &mut Vec<BriefingDecodedField>,
    include_metar_extras: bool,
) -> Vec<String> {
    let mut clauses = Vec::new();
    if let Some(wind) = tokens.iter().find_map(|t| parse_wind_token(t)) {
        push_field(fields, "Wind", wind.clone());
        clauses.push(format!("Wind: {wind}"));
    }
    if let Some(vis) = parse_visibility(tokens) {
        push_field(fields, "Visibility", vis.clone());
        clauses.push(format!("Visibility: {vis}"));
    }
    let wx = parse_present_weather(tokens);
    if !wx.is_empty() {
        let joined = wx.join(", ");
        push_field(fields, "Weather", joined.clone());
        clauses.push(format!("Weather: {joined}"));
    }
    if let Some((sky, ceiling)) = parse_sky_and_ceiling(tokens) {
        push_field(fields, "Clouds", sky.clone());
        clauses.push(match ceiling {
            Some(ceiling) => {
                push_field(fields, "Ceiling", ceiling.clone());
                format!("Clouds: {sky}, ceiling {ceiling}")
            }
            None => format!("Clouds: {sky}"),
        });
    }
    if include_metar_extras {
        if let Some(temps) = tokens.iter().find_map(|t| parse_temp_dew(t)) {
            push_field(fields, "Temperature and dew point", temps.clone());
            clauses.push(format!("Temperature and dew point: {temps}"));
        }
        if let Some(altim) = tokens.iter().find_map(|t| parse_altimeter(t)) {
            push_field(fields, "Altimeter", altim.clone());
            clauses.push(format!("Altimeter: {altim}"));
        }
    }
    clauses
}

fn parse_fm_label(tok: &str) -> Option<String> {
    let rest = tok.strip_prefix("FM")?;
    if rest.len() != 6 || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let day = rest.get(0..2)?;
    let hr = rest.get(2..4)?;
    let min = rest.get(4..6)?;
    Some(format!("From {day}/{hr}:{min}Z"))
}

fn parse_valid_period(tok: &str) -> Option<String> {
    let (a, b) = tok.split_once('/')?;
    if a.len() != 4 || b.len() != 4 {
        return None;
    }
    if !a.chars().all(|c| c.is_ascii_digit()) || !b.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let d1 = a.get(0..2)?;
    let h1 = a.get(2..4)?;
    let d2 = b.get(0..2)?;
    let h2 = b.get(2..4)?;
    Some(format!("Day {d1} {h1}:00Z – Day {d2} {h2}:00Z"))
}

fn format_short_period(tok: &str) -> Option<String> {
    let (a, b) = tok.split_once('/')?;
    if a.len() != 4 || b.len() != 4 {
        return None;
    }
    if !a.chars().all(|c| c.is_ascii_digit()) || !b.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let d1 = a.get(0..2)?;
    let h1 = a.get(2..4)?;
    let d2 = b.get(0..2)?;
    let h2 = b.get(2..4)?;
    Some(format!("{d1}/{h1}Z–{d2}/{h2}Z"))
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
            "NSW" => Some("No Significant Weather"),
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
            ("VV", "Sky hidden, vertical visibility", true),
        ];
        for (code, name, is_ceil) in prefixes {
            if let Some(rest) = tok.strip_prefix(code)
                && rest.len() >= 3
                && let Some(digits) = rest.get(0..3)
                && let Ok(hundreds) = digits.parse::<u32>()
            {
                let alt_ft = hundreds.saturating_mul(100);
                layers.push(format!("{name} {}", in_feet(alt_ft)));
                if is_ceil && ceiling_ft.is_none_or(|c| alt_ft < c) {
                    ceiling_ft = Some(alt_ft);
                }
            }
        }
    }
    if layers.is_empty() {
        return None;
    }
    let ceil_str = ceiling_ft.map(|c| format!("{} AGL", in_feet(c)));
    Some((layers.join(", "), ceil_str))
}

fn parse_temp_dew(tok: &str) -> Option<String> {
    let (t_raw, d_raw) = tok.split_once('/')?;
    if t_raw.is_empty() || d_raw.is_empty() {
        return None;
    }
    let t = parse_signed_celsius(t_raw)?;
    let d = parse_signed_celsius(d_raw)?;
    let spread = t.saturating_sub(d);
    // Close together means mist or fog is near.
    let close = (spread <= 2).then(|| format!(", {spread} °C apart"));
    Some(format!("{t} °C and {d} °C{}", close.unwrap_or_default()).replace('-', "\u{2212}"))
}

fn in_feet(feet: u32) -> String {
    match (feet / 1_000, feet % 1_000) {
        (0, rest) => format!("{rest} ft"),
        (thousands, rest) => format!("{thousands},{rest:03} ft"),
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
