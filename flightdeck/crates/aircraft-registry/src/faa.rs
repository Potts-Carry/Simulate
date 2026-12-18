//! FAA Civil Aviation Registry (`registry.faa.gov/AircraftInquiry/Search/NNumberResult`) parser.

use std::collections::BTreeMap;

use crate::doc8643::resolve_icao_type;
use crate::model::{AircraftRegistryRecord, RecordStatus, RegistryAuthority, RegistryError};
use crate::nnumber_hex::{format_mode_s_hex, nnumber_to_icao24, octal_mode_s_to_hex};

fn decode_html_entities(raw: &str) -> String {
    let named = raw
        .replace("&amp;", "&")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ");
    decode_numeric_entities(&named)
}

fn decode_numeric_entities(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(pos) = rest.find("&#") {
        let Some((head, tail)) = rest.split_at_checked(pos) else {
            break;
        };
        out.push_str(head);
        let Some(after_prefix) = tail.get(2..) else {
            out.push_str(tail);
            return out;
        };
        if let Some(semi) = after_prefix.find(';')
            && semi <= 6
            && let Some(code) = after_prefix.get(..semi)
            && let Some(ch) = parse_ascii_html_code(code)
        {
            out.push(ch);
            rest = after_prefix.get(semi.saturating_add(1)..).unwrap_or("");
            continue;
        }
        out.push_str("&#");
        rest = after_prefix;
    }
    out.push_str(rest);
    out
}

fn parse_ascii_html_code(code: &str) -> Option<char> {
    let val = if let Some(hex) = code.strip_prefix('x').or_else(|| code.strip_prefix('X')) {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        code.parse::<u32>().ok()?
    };
    (0x20..=0x7E).contains(&val).then(|| char::from(val as u8))
}

fn strip_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    collapse_whitespace(&decode_html_entities(&out))
}

fn collapse_whitespace(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for word in raw.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

fn extract_data_labels(html: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let needle = "data-label=\"";
    let mut rest = html;
    while let Some(pos) = rest.find(needle) {
        let after_needle = match rest.get(pos.saturating_add(needle.len())..) {
            Some(s) => s,
            None => break,
        };
        let Some(label_end) = after_needle.find('"') else {
            break;
        };
        let label = match after_needle.get(..label_end) {
            Some(s) => s.trim(),
            None => break,
        };
        let after_label = match after_needle.get(label_end..) {
            Some(s) => s,
            None => break,
        };
        let Some(tag_end) = after_label.find('>') else {
            break;
        };
        let content_start = match after_label.get(tag_end.saturating_add(1)..) {
            Some(s) => s,
            None => break,
        };
        let Some(td_close) = content_start.find("</td>") else {
            break;
        };
        let raw_val = match content_start.get(..td_close) {
            Some(s) => s,
            None => break,
        };
        if !label.is_empty() {
            let value = strip_html_tags(raw_val);
            let key = label.to_ascii_lowercase();
            if !value.is_empty() && value != "None" && !map.contains_key(&key) {
                map.insert(key, value);
            }
        }
        rest = match content_start.get(td_close.saturating_add(5)..) {
            Some(s) => s,
            None => break,
        };
    }
    map
}

fn field(fields: &BTreeMap<String, String>, key: &str) -> Option<String> {
    fields.get(&key.to_ascii_lowercase()).cloned()
}

fn build_display_name(
    year: Option<&str>,
    manufacturer: Option<&str>,
    model: Option<&str>,
) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(y) = year
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "None")
    {
        parts.push(y.to_string());
    }
    if let Some(mfr) = manufacturer.map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(title_case_token(mfr));
    }
    if let Some(mdl) = model.map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(mdl.to_string());
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

fn title_case_token(raw: &str) -> String {
    raw.split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    let mut s = String::new();
                    s.push(first.to_ascii_uppercase());
                    s.push_str(&chars.as_str().to_ascii_lowercase());
                    s
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn infer_record_status(fields: &BTreeMap<String, String>) -> RecordStatus {
    if field(fields, "type reservation").is_some() {
        return RecordStatus::Reserved;
    }
    match field(fields, "status")
        .as_deref()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some(s) if s.contains("valid") || s.contains("assigned") => RecordStatus::Valid,
        Some(s) if s.contains("deregistered") || s.contains("cancelled") => {
            RecordStatus::Deregistered
        }
        _ => RecordStatus::Unknown,
    }
}

fn resolve_mode_s_hex(fields: &BTreeMap<String, String>, clean_tail: &str) -> Option<String> {
    field(fields, "mode s code (base 16 / hex)")
        .map(|s| s.to_ascii_uppercase())
        .or_else(|| {
            field(fields, "mode s code (base 8 / oct)")
                .or_else(|| field(fields, "mode s code"))
                .and_then(|oct| octal_mode_s_to_hex(&oct))
        })
        .or_else(|| nnumber_to_icao24(clean_tail).map(format_mode_s_hex))
}

/// Parses an FAA Registry N-Number HTML inquiry page into a structured aircraft record.
pub fn parse_faa_html(
    normalized_tail: &str,
    html: &str,
) -> Result<AircraftRegistryRecord, RegistryError> {
    let clean_tail = normalized_tail.trim().to_ascii_uppercase();
    if clean_tail.is_empty() {
        return Err(RegistryError::InvalidRegistration(
            "tail registration is empty".to_string(),
        ));
    }

    let fields = extract_data_labels(html);
    if fields.is_empty() {
        let lower = html.to_ascii_lowercase();
        if lower.contains("is deregistered") {
            return Ok(deregistered_record(clean_tail));
        }
        if lower.contains("not assigned")
            || lower.contains("no record found")
            || lower.contains("not found")
        {
            return Err(RegistryError::NotFound(clean_tail));
        }
        return Err(RegistryError::ParseFailed(
            "FAA page contained no structured aircraft table cells".to_string(),
        ));
    }

    let status = infer_record_status(&fields);
    let manufacturer = field(&fields, "manufacturer name");
    let model = field(&fields, "model");
    let mfr_year = field(&fields, "mfr year");
    let classification = field(&fields, "classification");
    let mode_s_hex = resolve_mode_s_hex(&fields, &clean_tail);
    let doc_match = resolve_icao_type(
        manufacturer.as_deref(),
        model.as_deref(),
        classification.as_deref(),
    );

    Ok(AircraftRegistryRecord {
        registration: clean_tail,
        authority: RegistryAuthority::UsFaa,
        status,
        suggested_display_name: build_display_name(
            mfr_year.as_deref(),
            manufacturer.as_deref(),
            model.as_deref(),
        ),
        manufacturer,
        model,
        mfr_year,
        aircraft_type_desc: field(&fields, "aircraft type"),
        engine_type_desc: field(&fields, "engine type"),
        engine_manufacturer: field(&fields, "engine manufacturer"),
        engine_model: field(&fields, "engine model"),
        classification,
        serial_number: field(&fields, "serial number"),
        mode_s_hex,
        expiration_date: field(&fields, "expiration date"),
        suggested_icao_type: doc_match.as_ref().map(|m| m.icao_type.clone()),
        suggested_wake: doc_match.as_ref().map(|m| m.wake.clone()),
        suggested_typ_description: doc_match.and_then(|m| m.typ_description),
    })
}

fn deregistered_record(clean_tail: String) -> AircraftRegistryRecord {
    let mode_s_hex = nnumber_to_icao24(&clean_tail).map(format_mode_s_hex);
    AircraftRegistryRecord {
        registration: clean_tail,
        authority: RegistryAuthority::UsFaa,
        status: RecordStatus::Deregistered,
        suggested_display_name: None,
        manufacturer: None,
        model: None,
        mfr_year: None,
        aircraft_type_desc: None,
        engine_type_desc: None,
        engine_manufacturer: None,
        engine_model: None,
        classification: None,
        serial_number: None,
        mode_s_hex,
        expiration_date: None,
        suggested_icao_type: None,
        suggested_wake: None,
        suggested_typ_description: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_faa_aircraft_html() {
        let html = concat!(
            r#"<tr><td data-label="">Serial Number</td><td data-label="Serial Number">R172-2842   </td></tr>"#,
            r#"<tr><td data-label="">Status</td><td data-label="Status">Valid</td></tr>"#,
            r#"<tr><td data-label="Manufacturer Name">CESSNA   </td><td data-label="Model">R172K  </td></tr>"#,
            r#"<tr><td data-label="Mfr Year">1977</td><td data-label="Expiration Date">08/31/2028</td></tr>"#,
            r#"<tr><td data-label="Aircraft Type">Fixed Wing Single-Engine</td><td data-label="Engine Type">Reciprocating</td></tr>"#,
            r#"<tr><td data-label="Mode S Code (Base 16 / Hex)">A12239</td><td data-label="Classification">Standard</td></tr>"#,
            r#"<tr><td data-label="Engine Manufacturer">CONT MOTOR</td><td data-label="Engine Model">IO-360 SER</td></tr>"#,
        );
        let rec = parse_faa_html("N172SP", html);
        assert!(rec.is_ok());
        if let Ok(rec) = rec {
            assert_eq!(rec.status, RecordStatus::Valid);
            assert_eq!(rec.manufacturer.as_deref(), Some("CESSNA"));
            assert_eq!(rec.model.as_deref(), Some("R172K"));
            assert_eq!(rec.mfr_year.as_deref(), Some("1977"));
            assert_eq!(rec.mode_s_hex.as_deref(), Some("A12239"));
            assert_eq!(rec.suggested_icao_type.as_deref(), Some("C172"));
            assert_eq!(rec.suggested_wake.as_deref(), Some("L"));
            assert_eq!(
                rec.suggested_display_name.as_deref(),
                Some("1977 Cessna R172K")
            );
        }
    }

    #[test]
    fn parses_reserved_faa_nnumber_html() {
        let html = concat!(
            r#"<tr><td data-label="Type Reservation">Fee Paid</td></tr>"#,
            r#"<tr><td data-label="Mode S Code">50304523</td></tr>"#,
        );
        let rec = parse_faa_html("N1988", html);
        assert!(rec.is_ok());
        if let Ok(rec) = rec {
            assert_eq!(rec.status, RecordStatus::Reserved);
            assert_eq!(rec.mode_s_hex.as_deref(), Some("A18953"));
            assert_eq!(rec.suggested_icao_type, None);
        }
    }

    #[test]
    fn parses_deregistered_and_unassigned_faa_pages() {
        let dereg_html = "<div>N73700 is Deregistered</div>";
        let rec = parse_faa_html("N73700", dereg_html).expect("deregistered status");
        assert_eq!(rec.status, RecordStatus::Deregistered);
        assert_eq!(rec.mode_s_hex.as_deref(), Some("A9E77D"));
        assert_eq!(rec.suggested_icao_type, None);

        let unassigned_html = "<div>N9998Q is Not Assigned/Reserved</div>";
        let err = parse_faa_html("N9998Q", unassigned_html).expect_err("not found expected");
        assert!(matches!(err, RegistryError::NotFound(tail) if tail == "N9998Q"));
    }

    #[test]
    fn decodes_hex_entities_and_resolves_heavy_medium_dual_wake_airframes() {
        let cases = [
            ("N777UA", "BOEING", "777-222", "777-222", "B772", "H"),
            ("N501DN", "AIRBUS SAS", "A350-941", "A350-941", "A359", "H"),
            ("N350DN", "AIRBUS SAS", "A321-213", "A321-213", "A321", "M"),
            (
                "N628TS",
                "GULFSTREAM AEROSPACE CORP",
                "GVI (G650ER)",
                "GVI (G650ER)",
                "GLF6",
                "M",
            ),
            ("N350KA", "BEECH", "B300", "B300", "B350", "L/M"),
            (
                "N135EC",
                "EUROCOPTER DEUTSCHLAND GMBH",
                "EC 135 T2&#x2B;",
                "EC 135 T2+",
                "EC35",
                "L",
            ),
        ];
        for (tail, mfr, raw_mdl, expected_mdl, expected_type, expected_wake) in cases {
            let html = format!(
                r#"<tr><td data-label="Status">Valid</td></tr>
                   <tr><td data-label="Manufacturer Name">{mfr}</td><td data-label="Model">{raw_mdl}</td></tr>
                   <tr><td data-label="Classification">Standard</td></tr>"#
            );
            let rec = parse_faa_html(tail, &html).expect(tail);
            assert_eq!(rec.model.as_deref(), Some(expected_mdl), "{tail}");
            assert_eq!(
                rec.suggested_icao_type.as_deref(),
                Some(expected_type),
                "{tail}"
            );
            assert_eq!(rec.suggested_wake.as_deref(), Some(expected_wake), "{tail}");
        }
    }
}
