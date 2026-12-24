//! Cross-EFB flight-plan exchange codecs (`.fpl` v1 XML, `.gpx`, ForeFlight/Garmin URLs, and route text).

mod ats_route;
pub mod fpl_xml;
pub mod gpx;

use serde::{Deserialize, Serialize};

pub use ats_route::ats_message_route;
pub use fpl_xml::{export_garmin_fpl_xml, is_garmin_fpl_xml, parse_garmin_fpl_xml};
pub use gpx::{is_gpx_flight_plan_route, parse_gpx_route};

/// Raw waypoint extracted from `.fpl`, `.gpx`, or `FPN/RI` exchange documents.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeWaypoint {
    /// Waypoint identifier (`KEWR`, `SBJ`, `USER1`).
    pub identifier: String,
    /// Garmin waypoint type (`AIRPORT`, `VOR`, `NDB`, `INT`, `INT-VRP`, `USER WPT`).
    pub garmin_type: String,
    /// Optional 2-letter country/region code.
    pub country_code: String,
    /// Latitude in degrees, if present.
    pub latitude_deg: Option<f64>,
    /// Longitude in degrees, if present.
    pub longitude_deg: Option<f64>,
    /// Elevation in metres.
    pub elevation_m: f64,
    /// Optional comment string (`Name | ALT:... | TURN:...`).
    pub comment: String,
}

/// Host waypoint record supplied for `.fpl` XML export.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportWaypoint {
    /// Waypoint identifier.
    pub ident: String,
    /// Garmin type string (`AIRPORT`, `VOR`, `NDB`, `INT`, `INT-VRP`, `USER WPT`).
    pub garmin_type: String,
    /// Region / country code.
    pub region: String,
    /// Friendly name.
    pub name: String,
    /// Latitude in degrees.
    pub latitude_deg: f64,
    /// Longitude in degrees.
    pub longitude_deg: f64,
    /// Elevation in metres.
    pub altitude_datum_m: f64,
    /// Optional altitude constraint text (`@2000'`, `≥3000'`).
    pub altitude_label: Option<String>,
    /// Optional turn badge text (`◎ FO`, `L`, `R`).
    pub turn_badge: Option<String>,
}

/// Parsed result returned by [`parse_route_text_or_url`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedExchangeRoute {
    /// Human-readable source format label.
    pub format_label: String,
    /// Route name, if supplied by `.fpl` or `.gpx`.
    pub route_name: String,
    /// Tokenized route identifiers when parsed from URL/ICAO text.
    pub tokens: Vec<String>,
    /// Explicit coordinate-backed waypoints when parsed from `.fpl` or `.gpx`.
    pub explicit_waypoints: Option<Vec<ExchangeWaypoint>>,
}

/// Parsed `Name | ALT:... | TURN:...` metadata from a `.fpl` waypoint `<comment>`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentMetadata {
    /// Clean display name with metadata tags stripped.
    pub clean_name: String,
    /// Extracted altitude constraint string (`@2000'`, `>=3000`, etc.).
    pub altitude_raw: Option<String>,
    /// Extracted turn type (`"fly_over"` or `"fly_by"`).
    pub turn_type: Option<String>,
    /// Extracted forced turn direction (`"left"` or `"right"`).
    pub turn_direction: Option<String>,
}

/// Parses `.fpl` XML, `.gpx` routes, ForeFlight/Garmin/Sokoly deep links, ICAO `FPL` messages, or
/// space/dot-separated route strings.
#[must_use]
pub fn parse_route_text_or_url(raw: &str) -> Option<ParsedExchangeRoute> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('<') {
        if is_garmin_fpl_xml(trimmed)
            && let Some((route_name, wps)) = parse_garmin_fpl_xml(trimmed)
        {
            return Some(ParsedExchangeRoute {
                format_label: "Flight plan file (.fpl)".to_owned(),
                route_name,
                tokens: Vec::new(),
                explicit_waypoints: Some(wps),
            });
        }
        if is_gpx_flight_plan_route(trimmed)
            && let Some((route_name, wps)) = parse_gpx_route(trimmed)
        {
            return Some(ParsedExchangeRoute {
                format_label: "GPX Route".to_owned(),
                route_name,
                tokens: Vec::new(),
                explicit_waypoints: Some(wps),
            });
        }
    }
    if let Some((label, query_val)) = extract_efb_url_query(trimmed) {
        let tokens = tokenize_icao_route_text(&query_val);
        if !tokens.is_empty() {
            return Some(ParsedExchangeRoute {
                format_label: label.to_owned(),
                route_name: String::new(),
                tokens,
                explicit_waypoints: None,
            });
        }
    }
    let (format_label, tokens) = match ats_message_route(trimmed) {
        Some(tokens) => ("ICAO flight plan message", tokens),
        None => ("ICAO / ForeFlight Route", tokenize_icao_route_text(trimmed)),
    };
    if tokens.is_empty() {
        return None;
    }
    Some(ParsedExchangeRoute {
        format_label: format_label.to_owned(),
        route_name: String::new(),
        tokens,
        explicit_waypoints: None,
    })
}

/// Builds a `foreflightmobile://maps/search?q=...` deep link from exported waypoints.
#[must_use]
pub fn build_foreflight_launch_url(
    waypoints: &[ExportWaypoint],
    cruise_ktas: Option<f64>,
    cruise_altitude_ft: Option<i32>,
) -> Option<String> {
    if waypoints.is_empty() {
        return None;
    }
    let mut tokens: Vec<String> = waypoints
        .iter()
        .map(|wp| {
            let cleaned: String = wp
                .ident
                .trim()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .map(|c| c.to_ascii_uppercase())
                .collect();
            if cleaned.is_empty() || wp.ident.contains('/') || wp.garmin_type == "USER WPT" {
                format!("{:.4}/{:.4}", wp.latitude_deg, wp.longitude_deg)
            } else {
                cleaned
            }
        })
        .collect();
    if let Some(ktas) = cruise_ktas
        && ktas.is_finite()
        && ktas >= 25.0
    {
        tokens.push(format!("{}kts", ktas.round() as i32));
    }
    if let Some(alt_ft) = cruise_altitude_ft
        && alt_ft >= 500
    {
        tokens.push(format!("{alt_ft}ft"));
    }
    let joined = tokens.join("+");
    Some(format!("foreflightmobile://maps/search?q={joined}"))
}

/// Splits `Comment | ALT:... | TURN:...` embedded in `.fpl` waypoint comments.
#[must_use]
pub fn parse_comment_metadata(raw: &str) -> CommentMetadata {
    let mut name_parts = Vec::new();
    let mut out = CommentMetadata::default();
    for part in raw.split('|').map(str::trim).filter(|s| !s.is_empty()) {
        let up = part.to_ascii_uppercase();
        if up.starts_with("ALT:") {
            let val = part.get(4..).map(str::trim).unwrap_or("");
            if !val.is_empty() {
                out.altitude_raw = Some(val.to_owned());
            }
        } else if up.starts_with("TURN:") {
            let val = up.get(5..).map(str::trim).unwrap_or("");
            if val.contains("FO") || val.contains("OVER") || val.contains('◎') {
                out.turn_type = Some("fly_over".to_owned());
            } else if val.contains("BY") {
                out.turn_type = Some("fly_by".to_owned());
            }
            if val.ends_with("·L") || val == "L" || val.contains("LEFT") {
                out.turn_direction = Some("left".to_owned());
            } else if val.ends_with("·R") || val == "R" || val.contains("RIGHT") {
                out.turn_direction = Some("right".to_owned());
            }
        } else {
            name_parts.push(part);
        }
    }
    out.clean_name = name_parts.join(" | ");
    out
}

/// Tokenizes casual ForeFlight / SkyVector route strings (stripping `DCT` and `kts`/`ft` tags).
#[must_use]
pub fn tokenize_icao_route_text(raw: &str) -> Vec<String> {
    let cleaned = raw
        .to_ascii_uppercase()
        .replace('→', " ")
        .replace("->", " ")
        .replace("..", " ")
        .replace([',', ';'], " ");
    cleaned
        .split_whitespace()
        .map(str::trim)
        .filter(|tok| {
            if tok.is_empty() || matches!(*tok, "DCT" | "DIRECT" | "TO") {
                return false;
            }
            let lower = tok.to_ascii_lowercase();
            !lower.ends_with("kts")
                && !lower.ends_with("kt")
                && !lower.ends_with("mph")
                && !lower.ends_with("gph")
                && !lower.ends_with("pph")
                && !lower.ends_with("lph")
                && !lower.ends_with("ft")
        })
        .map(str::to_owned)
        .collect()
}

fn extract_efb_url_query(raw: &str) -> Option<(&'static str, String)> {
    let lower = raw.to_ascii_lowercase();
    let label = if lower.starts_with("foreflightmobile://") {
        "ForeFlight Link"
    } else if lower.starts_with("garminpilot://") {
        "Flight plan link"
    } else if lower.starts_with("sokolyefb://") {
        "Sokoly FPL Link"
    } else {
        return None;
    };
    let (_, after_scheme) = raw.split_once("://")?;
    if let Some((_, query)) = after_scheme.split_once('?') {
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=')
                && matches!(
                    k.to_ascii_lowercase().as_str(),
                    "q" | "route" | "fpl" | "plan" | "waypoints"
                )
            {
                return Some((label, percent_decode_plus(v)));
            }
        }
    }
    let path = after_scheme.trim_matches('/');
    Some((label, percent_decode_plus(path)))
}

fn percent_decode_plus(input: &str) -> String {
    let replaced = input.replace('+', " ");
    let bytes = replaced.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes.get(idx) == Some(&b'%')
            && let (Some(&h), Some(&l)) = (
                bytes.get(idx.saturating_add(1)),
                bytes.get(idx.saturating_add(2)),
            )
            && let (Some(hv), Some(lv)) = (hex_val(h), hex_val(l))
        {
            out.push((hv << 4) | lv);
            idx = idx.saturating_add(3);
            continue;
        }
        if let Some(&b) = bytes.get(idx) {
            out.push(b);
        }
        idx = idx.saturating_add(1);
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub(crate) fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn xml_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}
