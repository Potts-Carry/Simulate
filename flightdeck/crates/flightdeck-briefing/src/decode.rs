//! Shared deterministic METAR, TAF, and NOTAM plain-English decoder.

mod notam;
mod weather;

use crate::models::{BriefingAttentionItem, BriefingHazardCategory, BriefingSeverity};
use serde::{Deserialize, Serialize};

/// Single key/value decoded aviation attribute.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BriefingDecodedField {
    /// Human-readable field label (`Wind`, `Visibility`, `Ceiling`, `From ...`, ...).
    pub label: String,
    /// Decoded plain-English value (`Calm`, `2 SM`, `300 ft AGL`, ...).
    pub value: String,
}

/// Unified plain-English summary and structured fields produced by Rust decoders.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodedAviationReport {
    /// Complete plain-English summary suitable for EFB detail views and TTS/Copilot context.
    pub decoded_text: String,
    /// Ordered structured attribute pairs extracted deterministically from raw aviation text.
    pub fields: Vec<BriefingDecodedField>,
}

/// Decodes a raw `METAR` / `SPECI` observation string into plain English and structured fields.
#[must_use]
pub fn decode_metar_text(raw_metar: &str, flight_category: Option<&str>) -> DecodedAviationReport {
    weather::decode_metar_report(raw_metar, flight_category)
}

/// Decodes a raw `TAF` terminal aerodrome forecast into period-by-period English and fields.
#[must_use]
pub fn decode_taf_text(raw_taf: &str) -> DecodedAviationReport {
    weather::decode_taf_report(raw_taf)
}

/// Decodes the raw text of a NOTAM: its contractions become words, its times get a field.
#[must_use]
pub fn decode_notam_text(raw_notam: &str) -> DecodedAviationReport {
    notam::decode_notam_report(raw_notam)
}

/// What a raw NOTAM says, without its number and its times.
pub(crate) fn notice_words(raw_notam: &str) -> String {
    notam::notice_words(raw_notam)
}

/// Dispatches deterministic decoding by report kind (`"metar"`, `"taf"`, `"notam"`).
#[must_use]
pub fn decode_aviation_text(
    kind: &str,
    raw_text: &str,
    flight_category: Option<&str>,
) -> DecodedAviationReport {
    match kind.trim().to_ascii_lowercase().as_str() {
        "metar" | "speci" => decode_metar_text(raw_text, flight_category),
        "taf" => decode_taf_text(raw_text),
        _ => decode_notam_text(raw_text),
    }
}

/// Decodes a briefing item using the shared aviation decoders plus briefing route metadata.
#[must_use]
pub fn decode_briefing_item(
    item: &BriefingAttentionItem,
    along_track_nm: Option<f64>,
    cross_track_nm: Option<f64>,
) -> (String, Vec<BriefingDecodedField>) {
    let mut fields = collect_metadata_fields(item, along_track_nm, cross_track_nm);
    let report = match item.category {
        BriefingHazardCategory::Metar => {
            let src = prefer_encoded_then_plain(item);
            let mut r = decode_metar_text(src, item.flight_category.as_deref());
            let plain = item.plain_text.trim();
            if !plain.is_empty() && plain != item.encoded_text.trim() {
                r.decoded_text = plain.to_owned();
            }
            r
        }
        BriefingHazardCategory::Taf => {
            let src = prefer_encoded_then_plain(item);
            let mut r = decode_taf_text(src);
            let plain = item.plain_text.trim();
            if !plain.is_empty() && plain != item.encoded_text.trim() {
                r.decoded_text = plain.to_owned();
            }
            r
        }
        _ => decode_notice(item),
    };

    // What the briefing says about the item goes before what its text says.
    let from_briefing: Vec<String> = fields.iter().map(|f| f.label.clone()).collect();
    fields.extend(
        report
            .fields
            .into_iter()
            .filter(|f| !from_briefing.contains(&f.label)),
    );
    (report.decoded_text, fields)
}

fn decode_notice(item: &BriefingAttentionItem) -> DecodedAviationReport {
    let plain = item.plain_text.trim();
    let encoded = item.encoded_text.trim();
    let src = if !plain.is_empty() && plain != encoded {
        plain
    } else if !encoded.is_empty() {
        encoded
    } else {
        item.summary.trim()
    };
    let words = match item.category {
        // Its groups are positional, so replacing single ones would mislead.
        BriefingHazardCategory::Pirep => src.to_owned(),
        BriefingHazardCategory::WeatherAdvisory => notam::weather_words(src),
        _ if item.effective.is_some() => notam::notice_words(src),
        _ => return decode_notam_text(src),
    };
    DecodedAviationReport {
        decoded_text: words,
        fields: Vec::new(),
    }
}

pub(super) fn push_field(fields: &mut Vec<BriefingDecodedField>, label: &str, value: String) {
    let trimmed = value.trim();
    if !trimmed.is_empty() {
        fields.push(BriefingDecodedField {
            label: label.to_owned(),
            value: trimmed.to_owned(),
        });
    }
}

fn prefer_encoded_then_plain(item: &BriefingAttentionItem) -> &str {
    let encoded = item.encoded_text.trim();
    if !encoded.is_empty() {
        return encoded;
    }
    let plain = item.plain_text.trim();
    if !plain.is_empty() {
        return plain;
    }
    item.summary.trim()
}

fn collect_metadata_fields(
    item: &BriefingAttentionItem,
    along_track_nm: Option<f64>,
    cross_track_nm: Option<f64>,
) -> Vec<BriefingDecodedField> {
    let mut fields = Vec::new();
    push_field(
        &mut fields,
        "Category",
        category_label(item.category).to_owned(),
    );
    push_field(
        &mut fields,
        "Severity",
        severity_label(item.severity).to_owned(),
    );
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
                (Some(a), Some(b)) => format!("{a} to {b}"),
                _ => "Crosses planned route".to_owned(),
            }
        });
        push_field(&mut fields, "Route Crossing", text);
    }
    if let Some(along) = along_track_nm {
        let xtk = cross_track_nm
            .map(|c| format!(", {c:.1} NM off track"))
            .unwrap_or_default();
        push_field(
            &mut fields,
            "Route Position",
            format!("{along:.1} NM from dep{xtk}"),
        );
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

fn format_effective_window(start: Option<f64>, end: Option<f64>) -> Option<String> {
    match (
        start.and_then(format_utc_short),
        end.and_then(format_utc_short),
    ) {
        (Some(a), Some(b)) => Some(format!("from {a} until {b}")),
        (Some(a), None) => Some(format!("from {a} until further notice")),
        (None, Some(b)) => Some(format!("until {b}")),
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
    let name = month_name(month)?;
    Some(format!("{day} {name} {hour:02}:{minute:02}Z"))
}

fn month_name(month: u32) -> Option<&'static str> {
    const NAMES: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    NAMES
        .get(usize::try_from(month).ok()?.checked_sub(1)?)
        .copied()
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
