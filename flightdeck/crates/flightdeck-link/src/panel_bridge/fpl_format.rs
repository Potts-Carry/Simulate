//! Bidirectional Flight Plan exchange codecs (`Garmin .fpl` XML v1, `GPX`,
//! `foreflightmobile://` / `garminpilot://` URLs, Connext `FPN/RI`, JSON, and ICAO strings).

use std::collections::BTreeMap;

use crate::connext::plan::{decode_fpn_waypoints, json_escape};
use flightdeck_ownship::telemetry::RouteWaypoint;

/// Formats `waypoints` as a ForeFlight deep-link URL (`foreflightmobile://maps/search?q=...`).
#[must_use]
pub fn encode_foreflight_launch_url(waypoints: &[RouteWaypoint]) -> String {
    if waypoints.is_empty() {
        return String::from("foreflightmobile://maps/search?q=");
    }
    let mut tokens = Vec::with_capacity(waypoints.len());
    for wp in waypoints {
        let token = format_foreflight_token(wp);
        if !token.is_empty() {
            tokens.push(token);
        }
    }
    format!("foreflightmobile://maps/search?q={}", tokens.join("+"))
}

fn format_foreflight_token(wp: &RouteWaypoint) -> String {
    let trimmed = wp.ident.trim().to_ascii_uppercase();
    let looks_like_coord_label = trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('.')
        || trimmed.contains(',')
        || trimmed.contains('°');
    if !looks_like_coord_label
        && trimmed.len() <= 7
        && trimmed.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return trimmed;
    }
    if wp.has_coords && wp.latitude_deg.is_finite() && wp.longitude_deg.is_finite() {
        return format!("{:.4}/{:.4}", wp.latitude_deg, wp.longitude_deg);
    }
    trimmed
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '/' || *c == '.' || *c == '-')
        .collect()
}

/// Encodes `waypoints` as Garmin / ForeFlight FlightPlan v1 XML (`.fpl`).
#[must_use]
pub fn encode_garmin_fpl_xml(waypoints: &[RouteWaypoint], route_name: &str) -> String {
    let clean_name = xml_escape(if route_name.trim().is_empty() {
        "Simulate Panel Route"
    } else {
        route_name.trim()
    });
    let mut table = String::new();
    let mut route_pts = String::new();
    for (idx, wp) in waypoints.iter().enumerate() {
        let fallback = format!("WPT{:02}", idx.wrapping_add(1));
        let clean_ident: String = wp
            .ident
            .trim()
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_uppercase())
            .take(12)
            .collect();
        let ident = xml_escape(if clean_ident.is_empty() {
            &fallback
        } else {
            &clean_ident
        });
        let wp_type = if ident.len() == 3 || ident.len() == 4 {
            "AIRPORT"
        } else {
            "USER WAYPOINT"
        };
        table.push_str(&format!(
            "    <waypoint>\n      <identifier>{ident}</identifier>\n      <type>{wp_type}</type>\n      <lat>{:.6}</lat>\n      <lon>{:.6}</lon>\n    </waypoint>\n",
            wp.latitude_deg, wp.longitude_deg
        ));
        route_pts.push_str(&format!(
            "    <route-point>\n      <waypoint-identifier>{ident}</waypoint-identifier>\n      <waypoint-type>{wp_type}</waypoint-type>\n    </route-point>\n"
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<flight-plan xmlns=\"http://www8.garmin.com/xmlschemas/FlightPlan/v1\">\n  <waypoint-table>\n{table}  </waypoint-table>\n  <route>\n    <route-name>{clean_name}</route-name>\n{route_pts}  </route>\n</flight-plan>\n"
    )
}

/// Serializes `waypoints` and panel metadata as compact JSON (`GET /api/flightplan`).
#[must_use]
pub fn encode_flightplan_json(
    waypoints: &[RouteWaypoint],
    active_leg_index: usize,
    vehicle_label: &str,
) -> String {
    let ff_url = encode_foreflight_launch_url(waypoints);
    let route_tokens: Vec<String> = waypoints.iter().map(format_foreflight_token).collect();
    let route_str = route_tokens.join(" ");
    let mut wps_json = String::from("[");
    for (idx, wp) in waypoints.iter().enumerate() {
        if idx > 0 {
            wps_json.push(',');
        }
        wps_json.push_str(&format!(
            "{{\"ident\":\"{}\",\"latitude_deg\":{:.6},\"longitude_deg\":{:.6},\"has_coords\":{}}}",
            json_escape(&wp.ident),
            wp.latitude_deg,
            wp.longitude_deg,
            wp.has_coords
        ));
    }
    wps_json.push(']');
    format!(
        "{{\"vehicle\":\"{}\",\"active_leg_index\":{active_leg_index},\"route_string\":\"{}\",\"foreflight_url\":\"{}\",\"waypoints\":{wps_json}}}",
        json_escape(vehicle_label),
        json_escape(&route_str),
        json_escape(&ff_url),
    )
}

/// Parses Garmin `.fpl`, GPX routes, ForeFlight/Garmin URLs, Connext `FPN/RI`, JSON payloads,
/// or plain ICAO/coordinate route strings into ordered [`RouteWaypoint`]s.
#[must_use]
pub fn parse_external_flight_plan(raw: &str) -> Vec<RouteWaypoint> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.contains("<flight-plan") || trimmed.contains("<waypoint-table>") {
        let parsed = parse_fpl_xml(trimmed);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    if trimmed.contains("<gpx") || trimmed.contains("<rtept") || trimmed.contains("<wpt") {
        let parsed = parse_gpx_route(trimmed);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    if let Some(fpn_idx) = trimmed.find("FPN/") {
        let parsed = decode_fpn_waypoints(trimmed.get(fpn_idx..).unwrap_or(trimmed).as_bytes());
        if !parsed.is_empty() {
            return parsed;
        }
    }
    if trimmed.starts_with('{') {
        let parsed = parse_json_payload(trimmed);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    if let Some(q) = extract_url_route_query(trimmed) {
        let parsed = parse_route_tokens(&q);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    parse_route_tokens(trimmed)
}

fn parse_fpl_xml(xml: &str) -> Vec<RouteWaypoint> {
    let mut table = BTreeMap::<String, RouteWaypoint>::new();
    for block in xml_blocks(xml, "waypoint") {
        let ident = xml_tag_text(block, "identifier")
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        let lat = xml_tag_text(block, "lat").and_then(|s| s.trim().parse::<f64>().ok());
        let lon = xml_tag_text(block, "lon").and_then(|s| s.trim().parse::<f64>().ok());
        if let (false, Some(la), Some(lo)) = (ident.is_empty(), lat, lon)
            && la.is_finite()
            && lo.is_finite()
        {
            table.insert(
                ident.clone(),
                RouteWaypoint {
                    ident,
                    latitude_deg: la,
                    longitude_deg: lo,
                    has_coords: true,
                    altitude_constraint: None,
                },
            );
        }
    }
    let mut out = Vec::new();
    for block in xml_blocks(xml, "route-point") {
        let ident = xml_tag_text(block, "waypoint-identifier")
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        if ident.is_empty() {
            continue;
        }
        if let Some(wp) = table.get(&ident) {
            out.push(wp.clone());
        } else {
            out.push(bare_waypoint(&ident));
        }
    }
    if out.is_empty() {
        return table.into_values().collect();
    }
    out
}

fn parse_gpx_route(xml: &str) -> Vec<RouteWaypoint> {
    let mut out = Vec::new();
    for tag in ["rtept", "wpt"] {
        for block in xml_open_tag_blocks(xml, tag) {
            let lat = xml_attr_value(block, "lat").and_then(|s| s.parse::<f64>().ok());
            let lon = xml_attr_value(block, "lon").and_then(|s| s.parse::<f64>().ok());
            if let (Some(la), Some(lo)) = (lat, lon)
                && la.is_finite()
                && lo.is_finite()
            {
                let ident = xml_tag_text(block, "name")
                    .map(|s| s.trim().to_ascii_uppercase())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("WPT{:02}", out.len().wrapping_add(1)));
                out.push(RouteWaypoint {
                    ident,
                    latitude_deg: la,
                    longitude_deg: lo,
                    has_coords: true,
                    altitude_constraint: None,
                });
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    out
}

fn parse_json_payload(text: &str) -> Vec<RouteWaypoint> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    if let Some(arr) = val.get("waypoints").and_then(serde_json::Value::as_array) {
        let mut out = Vec::with_capacity(arr.len());
        for item in arr {
            let ident = item
                .get("ident")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_ascii_uppercase();
            let lat = item.get("latitude_deg").and_then(serde_json::Value::as_f64);
            let lon = item
                .get("longitude_deg")
                .and_then(serde_json::Value::as_f64);
            if let (Some(la), Some(lo)) = (lat, lon)
                && la.is_finite()
                && lo.is_finite()
            {
                let label = if ident.is_empty() {
                    format!("WPT{:02}", out.len().wrapping_add(1))
                } else {
                    ident
                };
                out.push(RouteWaypoint {
                    ident: label,
                    latitude_deg: la,
                    longitude_deg: lo,
                    has_coords: true,
                    altitude_constraint: None,
                });
            } else if !ident.is_empty() {
                out.push(bare_waypoint(&ident));
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    if let Some(route) = val.get("route").and_then(serde_json::Value::as_str) {
        if let Some(q) = extract_url_route_query(route) {
            return parse_route_tokens(&q);
        }
        return parse_route_tokens(route);
    }
    Vec::new()
}

fn extract_url_route_query(input: &str) -> Option<String> {
    let lower = input.to_ascii_lowercase();
    if !lower.starts_with("foreflightmobile:")
        && !lower.starts_with("garminpilot:")
        && !lower.starts_with("sokolyefb:")
    {
        return None;
    }
    let query = input.split_once('?')?.1;
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        if k.eq_ignore_ascii_case("q") || k.eq_ignore_ascii_case("route") {
            return Some(percent_decode_plus(v));
        }
    }
    None
}

fn parse_route_tokens(raw: &str) -> Vec<RouteWaypoint> {
    let normalized = raw.replace(['+', '\r', '\n', '\t', ','], " ");
    let mut out = Vec::new();
    for piece in normalized.split_whitespace() {
        let token = piece.trim();
        if token.is_empty() || is_foreflight_metadata_token(token) {
            continue;
        }
        if let Some((la, lo)) = parse_slash_lat_lon(token) {
            let label = format!("WPT{:02}", out.len().wrapping_add(1));
            out.push(RouteWaypoint {
                ident: label,
                latitude_deg: la,
                longitude_deg: lo,
                has_coords: true,
                altitude_constraint: None,
            });
            continue;
        }
        let upper = token.to_ascii_uppercase();
        if upper == "DCT" || upper == "DIRECT" {
            continue;
        }
        if (2..=7).contains(&upper.len()) && upper.bytes().all(|b| b.is_ascii_alphanumeric()) {
            out.push(bare_waypoint(&upper));
        }
    }
    out
}

fn parse_slash_lat_lon(token: &str) -> Option<(f64, f64)> {
    let (a, b) = token.split_once('/')?;
    let lat = a.trim().parse::<f64>().ok()?;
    let lon = b.trim().parse::<f64>().ok()?;
    if lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
    {
        Some((lat, lon))
    } else {
        None
    }
}

/// Whether `token` is a number with a unit or a time. Fixes such as `CRAFT` end like units.
fn is_foreflight_metadata_token(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    ["kts", "kt", "mph", "gph", "pph", "lph", "ft"]
        .iter()
        .filter_map(|unit| lower.strip_suffix(unit))
        .any(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
        || (lower.ends_with('z') && lower.contains('t') && lower.len() >= 15)
}

fn bare_waypoint(ident: &str) -> RouteWaypoint {
    RouteWaypoint {
        ident: ident.to_owned(),
        latitude_deg: 0.0,
        longitude_deg: 0.0,
        has_coords: false,
        altitude_constraint: None,
    }
}

fn percent_decode_plus(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0usize;
    while idx < bytes.len() {
        let Some(&b) = bytes.get(idx) else { break };
        if b == b'%'
            && let (Some(&hi), Some(&lo)) = (
                bytes.get(idx.wrapping_add(1)),
                bytes.get(idx.wrapping_add(2)),
            )
            && let (Some(h), Some(l)) = (hex_nibble(hi), hex_nibble(lo))
        {
            out.push((h << 4) | l);
            idx = idx.wrapping_add(3);
            continue;
        }
        out.push(if b == b'+' { b' ' } else { b });
        idx = idx.wrapping_add(1);
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let inner_start = start.wrapping_add(open.len());
        let after = rest.get(inner_start..).unwrap_or("");
        let Some(end) = after.find(&close) else {
            break;
        };
        if let Some(block) = after.get(..end) {
            out.push(block);
        }
        rest = after.get(end.wrapping_add(close.len())..).unwrap_or("");
    }
    out
}

fn xml_open_tag_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag} ");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after = rest.get(start..).unwrap_or("");
        let end = after.find(&close).or_else(|| after.find("/>"));
        let Some(end_idx) = end else { break };
        let advance = if after.get(end_idx..).is_some_and(|s| s.starts_with("/>")) {
            end_idx.wrapping_add(2)
        } else {
            end_idx.wrapping_add(close.len())
        };
        if let Some(block) = after.get(..advance) {
            out.push(block);
        }
        rest = after.get(advance..).unwrap_or("");
    }
    out
}

fn xml_tag_text<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let (_, after) = block.split_once(&open)?;
    let (inner, _) = after.split_once(&close)?;
    Some(inner)
}

fn xml_attr_value<'a>(block: &'a str, attr: &str) -> Option<&'a str> {
    let needle = format!("{attr}=\"");
    let (_, after) = block.split_once(&needle)?;
    let (val, _) = after.split_once('"')?;
    Some(val)
}
