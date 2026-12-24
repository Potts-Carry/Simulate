//! Weather advisories: SIGMETs, AIRMETs, G-AIRMETs, center weather advisories and flow control.

use super::geometry::{
    centroid, decode_html_entities, parse_altitude, parse_effective, parse_geometry, parse_passing,
    truncated,
};
use crate::models::{BriefingAttentionItem, BriefingHazardCategory, BriefingSeverity};
use serde_json::Value;

/// Kind of a weather advisory, as the weather store names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AdvisoryKind {
    ConvectiveSigmet,
    Sigmet,
    GAirmet,
    Airmet,
    CenterWeather,
    Warning,
}

impl AdvisoryKind {
    /// The name the weather store reads.
    pub(crate) const fn slug(self) -> &'static str {
        match self {
            Self::ConvectiveSigmet => "convective_sigmet",
            Self::Sigmet => "sigmet",
            Self::GAirmet => "g_airmet",
            Self::Airmet => "airmet",
            Self::CenterWeather => "cwa",
            Self::Warning => "warning",
        }
    }
}

/// A part of the briefing that holds advisories.
struct AdvisorySection {
    key: &'static str,
    /// Starts the title of each item.
    label: &'static str,
    severity: BriefingSeverity,
    /// `None` for what is not weather.
    kind: Option<AdvisoryKind>,
}

const fn section(
    key: &'static str,
    label: &'static str,
    severity: BriefingSeverity,
    kind: Option<AdvisoryKind>,
) -> AdvisorySection {
    AdvisorySection {
        key,
        label,
        severity,
        kind,
    }
}

const SECTIONS: [AdvisorySection; 21] = [
    section(
        "wst",
        "Convective SIGMET",
        BriefingSeverity::Warning,
        Some(AdvisoryKind::ConvectiveSigmet),
    ),
    section(
        "sevwx",
        "Severe weather",
        BriefingSeverity::Warning,
        Some(AdvisoryKind::Warning),
    ),
    section(
        "volcanicAshAdvisory",
        "Volcanic ash advisory",
        BriefingSeverity::Warning,
        Some(AdvisoryKind::Warning),
    ),
    section(
        "nhcbulletin",
        "Hurricane bulletin",
        BriefingSeverity::Warning,
        Some(AdvisoryKind::Warning),
    ),
    section(
        "flowControl",
        "Flow control",
        BriefingSeverity::Caution,
        None,
    ),
    section(
        "ws",
        "SIGMET",
        BriefingSeverity::Warning,
        Some(AdvisoryKind::Sigmet),
    ),
    section(
        "cwa",
        "Center Weather Advisory",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::CenterWeather),
    ),
    section(
        "gicing",
        "G-AIRMET Icing",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::GAirmet),
    ),
    section(
        "gifr",
        "G-AIRMET IFR",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::GAirmet),
    ),
    section(
        "gturblo",
        "G-AIRMET Turbulence, low altitude",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::GAirmet),
    ),
    section(
        "gturbhigh",
        "G-AIRMET Turbulence, high altitude",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::GAirmet),
    ),
    section(
        "gmtnobscn",
        "G-AIRMET Mountain obscuration",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::GAirmet),
    ),
    section(
        "gllws",
        "G-AIRMET Low-level wind shear",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::GAirmet),
    ),
    section(
        "gwindsgt30",
        "G-AIRMET Surface wind above 30 kt",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::GAirmet),
    ),
    section(
        "icing",
        "AIRMET Icing",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::Airmet),
    ),
    section(
        "ifr",
        "AIRMET IFR",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::Airmet),
    ),
    section(
        "turbolo",
        "AIRMET Turbulence, low altitude",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::Airmet),
    ),
    section(
        "turbohigh",
        "AIRMET Turbulence, high altitude",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::Airmet),
    ),
    section(
        "mtnobscn",
        "AIRMET Mountain obscuration",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::Airmet),
    ),
    section(
        "llws",
        "AIRMET Low-level wind shear",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::Airmet),
    ),
    section(
        "windsgt30",
        "AIRMET Surface wind above 30 kt",
        BriefingSeverity::Caution,
        Some(AdvisoryKind::Airmet),
    ),
];

/// Kind of the weather advisories in `section_key`, or `None` when it holds no weather.
pub(crate) fn advisory_kind(section_key: &str) -> Option<AdvisoryKind> {
    SECTIONS
        .iter()
        .find(|section| section.key == section_key)
        .and_then(|section| section.kind)
}

/// Parses SIGMET / AIRMET / G-AIRMET / CWA / Flow Control advisories.
pub fn parse_weather_advisories(
    ngb: &serde_json::Map<String, Value>,
    emit: &mut dyn FnMut(BriefingAttentionItem),
) {
    for section in &SECTIONS {
        let Some(raw_val) = ngb.get(section.key) else {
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
        emit_advisory_containers(section, &containers, emit);
    }
}

fn emit_advisory_containers(
    &AdvisorySection {
        key: section_key,
        label,
        severity,
        ..
    }: &AdvisorySection,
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
