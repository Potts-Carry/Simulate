//! Weather advisories: SIGMETs, AIRMETs, G-AIRMETs, center weather advisories and flow control.

use super::geometry::{
    centroid, decode_html_entities, parse_altitude, parse_effective, parse_geometry, parse_passing,
    truncated,
};
use crate::models::{BriefingAttentionItem, BriefingHazardCategory, BriefingSeverity};
use serde_json::Value;

/// Sections of the briefing that hold advisories, with the name and the severity of their items.
const SECTIONS: [(&str, &str, BriefingSeverity); 21] = [
    ("wst", "Convective SIGMET", BriefingSeverity::Warning),
    ("sevwx", "Severe weather", BriefingSeverity::Warning),
    (
        "volcanicAshAdvisory",
        "Volcanic ash advisory",
        BriefingSeverity::Warning,
    ),
    (
        "nhcbulletin",
        "Hurricane bulletin",
        BriefingSeverity::Warning,
    ),
    ("flowControl", "Flow control", BriefingSeverity::Caution),
    ("ws", "SIGMET", BriefingSeverity::Warning),
    ("cwa", "Center Weather Advisory", BriefingSeverity::Caution),
    ("gicing", "G-AIRMET Icing", BriefingSeverity::Caution),
    ("gifr", "G-AIRMET IFR", BriefingSeverity::Caution),
    (
        "gturblo",
        "G-AIRMET Turbulence, low altitude",
        BriefingSeverity::Caution,
    ),
    (
        "gturbhigh",
        "G-AIRMET Turbulence, high altitude",
        BriefingSeverity::Caution,
    ),
    (
        "gmtnobscn",
        "G-AIRMET Mountain obscuration",
        BriefingSeverity::Caution,
    ),
    (
        "gllws",
        "G-AIRMET Low-level wind shear",
        BriefingSeverity::Caution,
    ),
    (
        "gwindsgt30",
        "G-AIRMET Surface wind above 30 kt",
        BriefingSeverity::Caution,
    ),
    ("icing", "AIRMET Icing", BriefingSeverity::Caution),
    ("ifr", "AIRMET IFR", BriefingSeverity::Caution),
    (
        "turbolo",
        "AIRMET Turbulence, low altitude",
        BriefingSeverity::Caution,
    ),
    (
        "turbohigh",
        "AIRMET Turbulence, high altitude",
        BriefingSeverity::Caution,
    ),
    (
        "mtnobscn",
        "AIRMET Mountain obscuration",
        BriefingSeverity::Caution,
    ),
    (
        "llws",
        "AIRMET Low-level wind shear",
        BriefingSeverity::Caution,
    ),
    (
        "windsgt30",
        "AIRMET Surface wind above 30 kt",
        BriefingSeverity::Caution,
    ),
];

/// Parses SIGMET / AIRMET / G-AIRMET / CWA / Flow Control advisories.
pub fn parse_weather_advisories(
    ngb: &serde_json::Map<String, Value>,
    emit: &mut dyn FnMut(BriefingAttentionItem),
) {
    for (section_key, label, severity) in SECTIONS {
        let Some(raw_val) = ngb.get(section_key) else {
            continue;
        };
        let containers: Vec<&serde_json::Map<String, Value>> =
            if let Some(obj) = raw_val.as_object() {
                vec![obj]
            } else if let Some(arr) = raw_val.as_array() {
                arr.iter()
                    .filter_map(|v| v.get("airmets").and_then(Value::as_object))
                    .collect()
            } else {
                continue;
            };
        emit_advisory_containers(section_key, label, severity, &containers, emit);
    }
}

fn emit_advisory_containers(
    section_key: &str,
    label: &str,
    severity: BriefingSeverity,
    containers: &[&serde_json::Map<String, Value>],
    emit: &mut dyn FnMut(BriefingAttentionItem),
) {
    let mut running_idx: usize = 0;
    for section in containers {
        if section.get("isEmpty").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let mut sorted_keys: Vec<&String> = section.keys().collect();
        sorted_keys.sort();
        for key in sorted_keys {
            let Some(list) = section.get(key).and_then(Value::as_array) else {
                continue;
            };
            for entry in list {
                let idx = running_idx;
                running_idx = running_idx.wrapping_add(1);
                let geom = parse_geometry(entry.get("geometry"));
                let center = centroid(geom.as_ref());
                let text = extract_advisory_text(entry);
                let altitude = parse_altitude(entry.get("altitudeRange"));
                let code = entry
                    .get("series")
                    .and_then(Value::as_str)
                    .or_else(|| entry.get("id").and_then(Value::as_str))
                    .or_else(|| entry.get("hazard").and_then(Value::as_str))
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| section_key.to_ascii_uppercase());
                let summary_src = if text.is_empty() { label } else { &text };
                emit(BriefingAttentionItem {
                    id: format!("wx-{section_key}-{code}-{idx}"),
                    category: BriefingHazardCategory::WeatherAdvisory,
                    severity,
                    code: code.clone(),
                    title: format!("{label} {code}"),
                    summary: truncated(summary_src, 170),
                    encoded_text: text.clone(),
                    plain_text: text,
                    flight_category: None,
                    latitude_deg: center.map(|c| c.0),
                    longitude_deg: center.map(|c| c.1),
                    geometry: geom,
                    altitude_label: altitude.as_ref().map(crate::BriefingAltitudeRange::label),
                    notam_keyword: None,
                    sections: vec![section_key.to_owned()],
                    altitude,
                    passing: parse_passing(entry),
                    effective: parse_effective(entry.get("ngbSummarizationInformation")),
                });
            }
        }
    }
}

fn extract_advisory_text(entry: &Value) -> String {
    if let Some(text_obj) = entry.get("text").and_then(Value::as_object) {
        let raw = text_obj
            .get("plainText")
            .and_then(Value::as_str)
            .or_else(|| text_obj.get("encodedText").and_then(Value::as_str))
            .unwrap_or("");
        if !raw.is_empty() {
            return decode_html_entities(raw);
        }
    }
    for key in [
        "plainText",
        "rawText",
        "encodedText",
        "text",
        "summary",
        "hazard",
    ] {
        if let Some(s) = entry.get(key).and_then(Value::as_str)
            && !s.trim().is_empty()
        {
            return decode_html_entities(s);
        }
    }
    String::new()
}
