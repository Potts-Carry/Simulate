//! ForeFlight / Garmin GPX `<rte>` / `<wpt>` flight-plan parser (excluding `<trkpt>` track logs).

use crate::exchange::fpl_xml::{extract_tag_text, iter_tag_blocks};
use crate::exchange::{ExchangeWaypoint, xml_unescape};

/// Returns `true` when `text` is an editable GPX route/waypoint file rather than a recorded `<trkpt>` log.
#[must_use]
pub fn is_gpx_flight_plan_route(text: &str) -> bool {
    let prefix: String = text.chars().take(65_536).collect();
    let lower = prefix.to_ascii_lowercase();
    if !lower.contains("<gpx") || lower.contains("<trkpt") {
        return false;
    }
    lower.contains("<rtept") || lower.contains("<wpt")
}

/// Parses a GPX route (`<rte><rtept>`) or standalone `<wpt>` flight plan.
#[must_use]
pub fn parse_gpx_route(xml: &str) -> Option<(String, Vec<ExchangeWaypoint>)> {
    let route_name = iter_tag_blocks(xml, "rte")
        .into_iter()
        .find_map(|rte| extract_tag_text(rte, "name"))
        .unwrap_or_default();

    let route_wps = parse_gpx_point_elements(xml, "rtept");
    let chosen = if route_wps.is_empty() {
        parse_gpx_point_elements(xml, "wpt")
    } else {
        route_wps
    };
    (!chosen.is_empty()).then_some((route_name, chosen))
}

fn parse_gpx_point_elements(xml: &str, tag: &str) -> Vec<ExchangeWaypoint> {
    let open_prefix = format!("<{tag}");
    let close = format!("</{tag}>");
    let lower = xml.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(slice_lower) = lower.get(cursor..) {
        let Some(rel_start) = slice_lower.find(&open_prefix) else {
            break;
        };
        let abs_start = cursor.saturating_add(rel_start);
        let Some(after) = xml.get(abs_start..) else {
            break;
        };
        let Some(gt_rel) = after.find('>') else { break };
        let Some(open_tag) = after.get(..gt_rel) else {
            break;
        };
        let self_closing = open_tag.ends_with('/');
        let body_start = abs_start.saturating_add(gt_rel).saturating_add(1);
        let (body, next_cursor) = if self_closing {
            ("", body_start)
        } else {
            let Some(tail_lower) = lower.get(body_start..) else {
                break;
            };
            let Some(end_rel) = tail_lower.find(&close) else {
                break;
            };
            let body_end = body_start.saturating_add(end_rel);
            (
                xml.get(body_start..body_end).unwrap_or(""),
                body_end.saturating_add(close.len()),
            )
        };
        cursor = next_cursor;

        let lat = extract_attr_f64(open_tag, "lat");
        let lon = extract_attr_f64(open_tag, "lon");
        let mut ident = extract_tag_text(body, "name")
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        if ident.is_empty()
            && let (Some(la), Some(lo)) = (lat, lon)
        {
            ident = format!("{la:.2}/{lo:.2}");
        }
        if ident.is_empty() {
            continue;
        }
        let comment = extract_tag_text(body, "desc")
            .or_else(|| extract_tag_text(body, "cmt"))
            .unwrap_or_default();
        let elevation_m = extract_tag_text(body, "ele")
            .and_then(|s| s.trim().parse::<f64>().ok())
            .unwrap_or(0.0);
        let garmin_type = extract_tag_text(body, "type")
            .unwrap_or_else(|| "USER WPT".to_owned())
            .trim()
            .to_ascii_uppercase();
        out.push(ExchangeWaypoint {
            identifier: ident,
            garmin_type,
            country_code: String::new(),
            latitude_deg: lat,
            longitude_deg: lon,
            elevation_m,
            comment,
        });
    }
    out
}

fn extract_attr_f64(tag: &str, attr: &str) -> Option<f64> {
    let lower = tag.to_ascii_lowercase();
    let needle_dq = format!("{attr}=\"");
    let needle_sq = format!("{attr}='");
    if let Some(pos) = lower.find(&needle_dq) {
        let start = pos.saturating_add(needle_dq.len());
        let tail = tag.get(start..)?;
        let end = tail.find('"')?;
        return xml_unescape(tail.get(..end)?).trim().parse::<f64>().ok();
    }
    if let Some(pos) = lower.find(&needle_sq) {
        let start = pos.saturating_add(needle_sq.len());
        let tail = tag.get(start..)?;
        let end = tail.find('\'')?;
        return xml_unescape(tail.get(..end)?).trim().parse::<f64>().ok();
    }
    None
}
