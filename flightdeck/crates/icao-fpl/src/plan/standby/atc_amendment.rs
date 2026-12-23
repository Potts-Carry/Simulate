//! Smart parser for pasted ATC clearances, PDCs, and route amendments.

use serde::{Deserialize, Serialize};

use crate::icao::CruisingLevel;

/// Parsed fields extracted from a pasted ATC clearance, PDC, or reroute message.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedAtcAmendment {
    /// Cleaned uppercase ICAO Item 15 route text.
    pub route_raw: String,
    /// Optional cruising level parsed from clearance/altitude phrases or standalone tokens.
    #[serde(default)]
    pub cruising_level: Option<CruisingLevel>,
    /// Optional departure identifier if extracted.
    #[serde(default)]
    pub departure: Option<String>,
    /// Optional changed destination identifier captured from `CLEARED TO <dest>`.
    #[serde(default)]
    pub destination: Option<String>,
}

/// Parses a pasted ATC amendment, PDC, or reroute string into a clean uppercase Item 15 route
/// and optional altitude/airport updates.
///
/// Strips common prefixes (`CLEARED TO <dest> VIA`, `ROUTE:`, `AMENDED ROUTE:`, `REROUTE:`),
/// removes redundant leading departure / trailing destination airports matching the active plan
/// (or captures a changed destination explicitly given after `CLEARED TO`), and extracts
/// altitude tokens (`MAINTAIN FL240`, `CLIMB AND MAINTAIN 7000`, `DESCEND AND MAINTAIN 5000`,
/// `FL240`, `A070`).
#[must_use]
pub fn parse_atc_amendment_clipboard(
    raw: &str,
    active_dep: Option<&str>,
    active_dest: Option<&str>,
) -> ParsedAtcAmendment {
    let active_dep_norm = normalize_opt_ident(active_dep);
    let active_dest_norm = normalize_opt_ident(active_dest);
    let tokens = tokenize_normalized(raw);
    let (body_tokens, cleared_dest) = strip_leading_prefixes(&tokens);

    let destination = cleared_dest
        .as_deref()
        .filter(|d| Some(*d) != active_dest_norm.as_deref())
        .map(str::to_owned);

    let (mut route_tokens, cruising_level) = extract_altitudes(body_tokens);

    if let (Some(first), Some(dep)) = (route_tokens.first(), active_dep_norm.as_deref())
        && first == dep
    {
        route_tokens.remove(0);
    }

    if let Some(last) = route_tokens.last()
        && (Some(last.as_str()) == active_dest_norm.as_deref()
            || Some(last.as_str()) == cleared_dest.as_deref())
    {
        route_tokens.pop();
    }

    ParsedAtcAmendment {
        route_raw: route_tokens.join(" "),
        cruising_level,
        departure: None,
        destination,
    }
}

fn normalize_opt_ident(raw: Option<&str>) -> Option<String> {
    raw.map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
}

fn tokenize_normalized(raw: &str) -> Vec<String> {
    raw.split_whitespace()
        .map(|tok| {
            tok.to_ascii_uppercase()
                .trim_matches(|c: char| matches!(c, ',' | ';' | '.'))
                .to_owned()
        })
        .filter(|tok| !tok.is_empty())
        .collect()
}

fn strip_leading_prefixes(tokens: &[String]) -> (&[String], Option<String>) {
    let mut rest = tokens;
    let mut cleared_dest: Option<String> = None;

    loop {
        if let Some(after) = strip_label_prefix(rest) {
            rest = after;
            continue;
        }
        if rest.first().map(String::as_str) == Some("CLEARED")
            && rest.get(1).map(String::as_str) == Some("TO")
            && let Some(dest) = rest.get(2)
            && is_airport_token(dest)
        {
            cleared_dest = Some(dest.clone());
            let skip = if rest.get(3).map(String::as_str) == Some("VIA") {
                4
            } else {
                3
            };
            rest = rest.get(skip..).unwrap_or(&[]);
            continue;
        }
        break;
    }

    (rest, cleared_dest)
}

fn strip_label_prefix(tokens: &[String]) -> Option<&[String]> {
    let first = tokens.first().map(String::as_str)?;
    if matches!(first, "ROUTE:" | "REROUTE:" | "AMENDED:" | "PDC:") {
        return tokens.get(1..);
    }
    if first == "AMENDED" && tokens.get(1).map(String::as_str) == Some("ROUTE:") {
        return tokens.get(2..);
    }
    None
}

fn is_airport_token(tok: &str) -> bool {
    (2..=5).contains(&tok.len()) && tok.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn extract_altitudes(tokens: &[String]) -> (Vec<String>, Option<CruisingLevel>) {
    let mut kept = Vec::with_capacity(tokens.len());
    let mut level: Option<CruisingLevel> = None;
    let mut idx: usize = 0;

    while let Some(tok) = tokens.get(idx) {
        if let Some((parsed_lvl, consumed)) = try_consume_maintain_phrase(tokens, idx) {
            level = Some(parsed_lvl);
            idx = idx.saturating_add(consumed);
            continue;
        }
        if let Some(parsed_lvl) = parse_standalone_altitude_token(tok) {
            level = Some(parsed_lvl);
            idx = idx.wrapping_add(1);
            continue;
        }
        kept.push(tok.clone());
        idx = idx.wrapping_add(1);
    }

    (kept, level)
}

fn try_consume_maintain_phrase(tokens: &[String], idx: usize) -> Option<(CruisingLevel, usize)> {
    let first = tokens.get(idx).map(String::as_str)?;
    let offset = if matches!(first, "CLIMB" | "DESCEND")
        && tokens.get(idx.saturating_add(1)).map(String::as_str) == Some("AND")
        && tokens.get(idx.saturating_add(2)).map(String::as_str) == Some("MAINTAIN")
    {
        3
    } else if first == "MAINTAIN" {
        1
    } else {
        return None;
    };
    let alt_tok = tokens.get(idx.saturating_add(offset))?;
    let lvl = parse_clearance_altitude(alt_tok)?;
    let mut consumed = offset.saturating_add(1);
    if tokens
        .get(idx.saturating_add(consumed))
        .is_some_and(|t| matches!(t.as_str(), "FT" | "FEET" | "MSL"))
    {
        consumed = consumed.saturating_add(1);
    }
    Some((lvl, consumed))
}

fn parse_clearance_altitude(raw: &str) -> Option<CruisingLevel> {
    let cleaned: String = raw.chars().filter(|c| *c != ',' && *c != '.').collect();
    if let Some(lvl) = parse_standalone_altitude_token(&cleaned) {
        return Some(lvl);
    }
    if cleaned.bytes().all(|b| b.is_ascii_digit())
        && let Ok(feet) = cleaned.parse::<i32>()
        && (100..=99_900).contains(&feet)
        && feet % 100 == 0
    {
        return Some(CruisingLevel::from_feet(feet));
    }
    None
}

fn parse_standalone_altitude_token(tok: &str) -> Option<CruisingLevel> {
    if let Some(rest) = tok.strip_prefix("FL") {
        if rest.len() == 3 && rest.bytes().all(|b| b.is_ascii_digit()) {
            let val = rest.parse::<u16>().ok()?;
            if (180..=999).contains(&val) {
                return Some(CruisingLevel::FlightLevel(val));
            }
            if (1..=179).contains(&val) {
                return Some(CruisingLevel::AltitudeHundredsFt(val));
            }
        }
        return None;
    }
    if tok.len() == 4
        && (tok.starts_with('A') || tok.starts_with('F'))
        && tok
            .get(1..)
            .is_some_and(|r| r.bytes().all(|b| b.is_ascii_digit()))
    {
        return CruisingLevel::parse(tok).ok();
    }
    if tok.len() == 5
        && tok.starts_with('S')
        && tok
            .get(1..)
            .is_some_and(|r| r.bytes().all(|b| b.is_ascii_digit()))
    {
        return CruisingLevel::parse(tok).ok();
    }
    None
}
