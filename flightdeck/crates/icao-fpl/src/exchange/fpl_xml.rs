//! Garmin / ForeFlight `.fpl` v1 XML parser & exporter (migrated from Swift).

use crate::exchange::{
    ExchangeWaypoint, ExportWaypoint, parse_comment_metadata, xml_escape, xml_unescape,
};

/// Returns `true` when `text` looks like a Garmin/ForeFlight `.fpl` XML flight plan.
#[must_use]
pub fn is_garmin_fpl_xml(text: &str) -> bool {
    let prefix: String = text.chars().take(8192).collect();
    let lower = prefix.to_ascii_lowercase();
    lower.contains("<flight-plan") || lower.contains("garmin.com/xmlschemas/flightplan")
}

/// Parses a Garmin `.fpl` XML document (`<waypoint-table>` + `<route><route-point>`).
#[must_use]
pub fn parse_garmin_fpl_xml(xml: &str) -> Option<(String, Vec<ExchangeWaypoint>)> {
    let route_name = extract_tag_text(xml, "route-name").unwrap_or_default();
    let table = parse_fpl_waypoint_table(xml);
    let mut ordered = resolve_fpl_route_points(xml, &table);
    if ordered.is_empty() {
        ordered = table;
    }
    (!ordered.is_empty()).then_some((route_name, ordered))
}

fn parse_fpl_waypoint_table(xml: &str) -> Vec<ExchangeWaypoint> {
    let mut table = Vec::new();
    for block in iter_tag_blocks(xml, "waypoint") {
        let ident = extract_tag_text(block, "identifier")
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        if ident.is_empty() {
            continue;
        }
        table.push(ExchangeWaypoint {
            identifier: ident,
            garmin_type: extract_tag_text(block, "type")
                .unwrap_or_else(|| "USER WPT".to_owned())
                .trim()
                .to_ascii_uppercase(),
            country_code: extract_tag_text(block, "country-code")
                .unwrap_or_default()
                .trim()
                .to_ascii_uppercase(),
            latitude_deg: extract_tag_text(block, "lat").and_then(|s| s.trim().parse::<f64>().ok()),
            longitude_deg: extract_tag_text(block, "lon")
                .and_then(|s| s.trim().parse::<f64>().ok()),
            elevation_m: extract_tag_text(block, "elevation")
                .and_then(|s| s.trim().parse::<f64>().ok())
                .unwrap_or(0.0),
            comment: extract_tag_text(block, "comment").unwrap_or_default(),
        });
    }
    table
}

fn resolve_fpl_route_points(xml: &str, table: &[ExchangeWaypoint]) -> Vec<ExchangeWaypoint> {
    let mut ordered = Vec::new();
    for rp_block in iter_tag_blocks(xml, "route-point") {
        let ident = extract_tag_text(rp_block, "waypoint-identifier")
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        if ident.is_empty() {
            continue;
        }
        let rp_type = extract_tag_text(rp_block, "waypoint-type")
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        let rp_country = extract_tag_text(rp_block, "waypoint-country-code")
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        let matched = table
            .iter()
            .find(|w| {
                w.identifier.eq_ignore_ascii_case(&ident)
                    && (rp_type.is_empty() || w.garmin_type.eq_ignore_ascii_case(&rp_type))
                    && (rp_country.is_empty() || w.country_code.eq_ignore_ascii_case(&rp_country))
            })
            .or_else(|| {
                table
                    .iter()
                    .find(|w| w.identifier.eq_ignore_ascii_case(&ident))
            })
            .cloned();
        ordered.push(matched.unwrap_or(ExchangeWaypoint {
            identifier: ident,
            garmin_type: if rp_type.is_empty() {
                "USER WPT".to_owned()
            } else {
                rp_type
            },
            country_code: rp_country,
            latitude_deg: None,
            longitude_deg: None,
            elevation_m: 0.0,
            comment: String::new(),
        }));
    }
    ordered
}

/// Exports ordered waypoints into a standards-compliant Garmin / ForeFlight `.fpl` v1 XML document.
#[must_use]
pub fn export_garmin_fpl_xml(
    waypoints: &[ExportWaypoint],
    route_name: Option<&str>,
    created_iso_utc: &str,
) -> Option<String> {
    if waypoints.is_empty() {
        return None;
    }
    let first = waypoints.first().map_or("ORIGIN", |w| w.ident.as_str());
    let last = waypoints.last().map_or("DEST", |w| w.ident.as_str());
    let effective_name = route_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| format!("{first} TO {last}"), str::to_owned);

    let mut unique: Vec<&ExportWaypoint> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for wp in waypoints {
        let key = format!("{}|{}", wp.ident.to_ascii_uppercase(), wp.garmin_type);
        if seen.insert(key) {
            unique.push(wp);
        }
    }

    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    xml.push_str("<flight-plan xmlns=\"http://www8.garmin.com/xmlschemas/FlightPlan/v1\">\n");
    xml.push_str(&format!(
        "  <created>{}</created>\n",
        xml_escape(created_iso_utc)
    ));
    xml.push_str("  <waypoint-table>\n");
    for wp in unique {
        append_waypoint_xml(&mut xml, wp);
    }
    xml.push_str("  </waypoint-table>\n");
    xml.push_str("  <route>\n");
    xml.push_str(&format!(
        "    <route-name>{}</route-name>\n",
        xml_escape(&effective_name)
    ));
    xml.push_str("    <flight-plan-index>1</flight-plan-index>\n");
    for wp in waypoints {
        xml.push_str("    <route-point>\n");
        xml.push_str(&format!(
            "      <waypoint-identifier>{}</waypoint-identifier>\n",
            xml_escape(&wp.ident.to_ascii_uppercase())
        ));
        xml.push_str(&format!(
            "      <waypoint-type>{}</waypoint-type>\n",
            xml_escape(&wp.garmin_type)
        ));
        xml.push_str(&format!(
            "      <waypoint-country-code>{}</waypoint-country-code>\n",
            xml_escape(&wp.region)
        ));
        xml.push_str("    </route-point>\n");
    }
    xml.push_str("  </route>\n</flight-plan>\n");
    Some(xml)
}

fn append_waypoint_xml(xml: &mut String, wp: &ExportWaypoint) {
    let mut comment_parts = vec![wp.name.clone()];
    if let Some(alt) = wp.altitude_label.as_deref().filter(|s| !s.is_empty()) {
        comment_parts.push(format!("ALT:{alt}"));
    }
    if let Some(turn) = wp.turn_badge.as_deref().filter(|s| !s.is_empty()) {
        comment_parts.push(format!("TURN:{turn}"));
    }
    let _ = parse_comment_metadata;
    xml.push_str("    <waypoint>\n");
    xml.push_str(&format!(
        "      <identifier>{}</identifier>\n",
        xml_escape(&wp.ident.to_ascii_uppercase())
    ));
    xml.push_str(&format!(
        "      <type>{}</type>\n",
        xml_escape(&wp.garmin_type)
    ));
    xml.push_str(&format!(
        "      <country-code>{}</country-code>\n",
        xml_escape(&wp.region)
    ));
    xml.push_str(&format!("      <lat>{:.6}</lat>\n", wp.latitude_deg));
    xml.push_str(&format!("      <lon>{:.6}</lon>\n", wp.longitude_deg));
    xml.push_str(&format!(
        "      <comment>{}</comment>\n",
        xml_escape(&comment_parts.join(" | "))
    ));
    if wp.altitude_datum_m.abs() > 0.1 {
        xml.push_str(&format!(
            "      <elevation>{:.1}</elevation>\n",
            wp.altitude_datum_m
        ));
    }
    xml.push_str("    </waypoint>\n");
}

/// Extracts inner text for the first matching `<tag>` / `<ns:tag>` element.
pub(crate) fn extract_tag_text(xml: &str, tag_local: &str) -> Option<String> {
    let open_plain = format!("<{tag_local}>");
    let open_attr = format!("<{tag_local} ");
    let close = format!("</{tag_local}>");
    let lower = xml.to_ascii_lowercase();
    let start_pos = lower.find(&open_plain).or_else(|| lower.find(&open_attr))?;
    let after_open = xml.get(start_pos..)?;
    let gt_rel = after_open.find('>')?;
    let content_start = start_pos.saturating_add(gt_rel).saturating_add(1);
    let tail_lower = lower.get(content_start..)?;
    let end_rel = tail_lower.find(&close)?;
    let raw = xml.get(content_start..content_start.saturating_add(end_rel))?;
    Some(xml_unescape(raw.trim()))
}

/// Iterates inner blocks between `<tag...>` and `</tag>`.
pub(crate) fn iter_tag_blocks<'a>(xml: &'a str, tag_local: &str) -> Vec<&'a str> {
    let open_plain = format!("<{tag_local}>");
    let open_attr = format!("<{tag_local} ");
    let close = format!("</{tag_local}>");
    let lower = xml.to_ascii_lowercase();
    let mut blocks = Vec::new();
    let mut cursor = 0usize;
    while let Some(slice_lower) = lower.get(cursor..) {
        let next_plain = slice_lower.find(&open_plain);
        let next_attr = slice_lower.find(&open_attr);
        let Some(rel_start) = min_opt(next_plain, next_attr) else {
            break;
        };
        let abs_start = cursor.saturating_add(rel_start);
        let Some(after_open) = xml.get(abs_start..) else {
            break;
        };
        let Some(gt_rel) = after_open.find('>') else {
            break;
        };
        let body_start = abs_start.saturating_add(gt_rel).saturating_add(1);
        let Some(tail_lower) = lower.get(body_start..) else {
            break;
        };
        let Some(end_rel) = tail_lower.find(&close) else {
            break;
        };
        let body_end = body_start.saturating_add(end_rel);
        if let Some(body) = xml.get(body_start..body_end) {
            blocks.push(body);
        }
        cursor = body_end.saturating_add(close.len());
    }
    blocks
}

fn min_opt(a: Option<usize>, b: Option<usize>) -> Option<usize> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}
