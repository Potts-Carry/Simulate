//! NOTAM, `ddntm` closed/unsafe, and `uoa` parser + §5.7 severity grader.

use super::geometry::{
    centroid, decode_html_entities, parse_altitude, parse_effective, parse_geometry, parse_passing,
    parse_uoa_geometry, truncated,
};
use crate::decode::notice_words;
use crate::models::{
    BriefingAttentionItem, BriefingFlightRules, BriefingHazardCategory, BriefingSeverity,
    NgbParseContext,
};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

struct RawNotam<'a> {
    id: String,
    section: String,
    record: &'a Value,
}

fn is_informational_notam_section(section: &str) -> bool {
    matches!(section, "ntmgenfdc" | "ntmintl" | "ntmmil")
}

fn is_airspace_notam_section(section: &str) -> bool {
    matches!(section, "ntmairspace" | "ntmsua")
}

/// Parses `ddntm` and every `ntm*` section in `ngb`, deduplicating by stable `notam_id`.
#[must_use]
pub fn parse_notams(
    ngb: &serde_json::Map<String, Value>,
    context: &NgbParseContext,
) -> Vec<BriefingAttentionItem> {
    let mut section_keys = Vec::with_capacity(16);
    section_keys.push("ddntm".to_owned());
    let mut ntm_keys: Vec<String> = ngb
        .keys()
        .filter(|k| k.starts_with("ntm"))
        .cloned()
        .collect();
    ntm_keys.sort();
    section_keys.extend(ntm_keys);

    let mut order: Vec<String> = Vec::new();
    let mut first: HashMap<String, RawNotam<'_>> = HashMap::new();
    let mut sections: HashMap<String, Vec<String>> = HashMap::new();

    for key in &section_keys {
        let Some(section) = ngb.get(key) else {
            continue;
        };
        if is_explicitly_empty(section) {
            continue;
        }
        let mut records: Vec<&Value> = Vec::new();
        collect_notam_records(section, &mut records);
        for record in records {
            let id = notam_id(record);
            if !first.contains_key(&id) {
                first.insert(
                    id.clone(),
                    RawNotam {
                        id: id.clone(),
                        section: key.clone(),
                        record,
                    },
                );
                order.push(id.clone());
            }
            let entry = sections.entry(id).or_default();
            if !entry.iter().any(|s| s == key) {
                entry.push(key.clone());
            }
        }
    }

    let mut key_airports = context.key_airports.clone();
    key_airports.extend(closed_unsafe_locations(ngb.get("ddntm")));

    order
        .into_iter()
        .filter_map(|id| {
            let raw = first.get(&id)?;
            let is_closed_unsafe = raw.section == "ddntm";
            let severity = if is_closed_unsafe {
                BriefingSeverity::Warning
            } else {
                notam_severity(raw.record, &raw.section, context, &key_airports)
            };
            let secs = sections
                .get(&raw.id)
                .cloned()
                .unwrap_or_else(|| vec![raw.section.clone()]);
            Some(build_notam_item(
                raw.record,
                &raw.id,
                if is_closed_unsafe {
                    BriefingHazardCategory::ClosedUnsafeNotam
                } else {
                    BriefingHazardCategory::Notam
                },
                severity,
                secs,
            ))
        })
        .collect()
}

fn is_explicitly_empty(value: &Value) -> bool {
    value
        .get("isEmpty")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn collect_notam_records<'a>(value: &'a Value, out: &mut Vec<&'a Value>) {
    if let Some(dict) = value.as_object() {
        if dict.contains_key("notamNumber") {
            out.push(value);
            return;
        }
        if dict.get("isEmpty").and_then(Value::as_bool) == Some(true) {
            return;
        }
        let mut keys: Vec<&String> = dict.keys().filter(|k| k.as_str() != "geometry").collect();
        keys.sort();
        for key in keys {
            if let Some(child) = dict.get(key) {
                collect_notam_records(child, out);
            }
        }
    } else if let Some(list) = value.as_array() {
        for element in list {
            collect_notam_records(element, out);
        }
    }
}

/// Stable ID matching the PDF spelling (`!EWR 12/069`, `KZNY A0429/09`, or `location-number`).
#[must_use]
pub fn notam_id(record: &Value) -> String {
    let encoded = record
        .get("encodedText")
        .and_then(Value::as_str)
        .or_else(|| record.get("notamTextEncoded").and_then(Value::as_str))
        .unwrap_or("");
    let decoded = decode_html_entities(encoded);
    let mut iter = decoded.split_whitespace();
    if let (Some(first), Some(second)) = (iter.next(), iter.next())
        && (first.starts_with('!') || is_icao_notam_number(first, second))
    {
        return format!("{first} {second}");
    }
    let loc = record
        .get("notamLocation")
        .and_then(Value::as_str)
        .unwrap_or("?");
    let num = record
        .get("notamNumber")
        .and_then(Value::as_str)
        .unwrap_or("?");
    format!("{loc}-{num}")
}

/// International NOTAM pattern: 4-letter uppercase ICAO location + `[A-Z][0-9]{4}/[0-9]{2}`.
#[must_use]
pub fn is_icao_notam_number(location: &str, number: &str) -> bool {
    if location.len() != 4 || !location.bytes().all(|b| b.is_ascii_uppercase()) {
        return false;
    }
    let bytes = number.as_bytes();
    bytes.len() == 8
        && bytes.first().is_some_and(u8::is_ascii_uppercase)
        && bytes
            .get(1..5)
            .is_some_and(|s| s.iter().all(u8::is_ascii_digit))
        && bytes.get(5) == Some(&b'/')
        && bytes
            .get(6..8)
            .is_some_and(|s| s.iter().all(u8::is_ascii_digit))
}

fn closed_unsafe_locations(ddntm: Option<&Value>) -> Vec<String> {
    let Some(groups) = ddntm
        .and_then(|v| v.get("closedUnsafeNotam"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    groups
        .iter()
        .filter_map(|g| {
            g.get("location")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        })
        .collect()
}

/// Grades a single NOTAM record per `design-briefing-map §5.7`.
#[must_use]
pub fn notam_severity(
    record: &Value,
    section: &str,
    context: &NgbParseContext,
    key_airports: &[String],
) -> BriefingSeverity {
    let raw_encoded = record
        .get("encodedText")
        .and_then(Value::as_str)
        .or_else(|| record.get("notamTextEncoded").and_then(Value::as_str))
        .unwrap_or("");
    let text = decode_html_entities(raw_encoded).to_ascii_uppercase();
    let keyword = normalized_keyword(record.get("notamKeyword"));
    let location = record
        .get("notamLocation")
        .and_then(Value::as_str)
        .unwrap_or("");
    let at_key_airport = key_airports.iter().any(|ap| same_airport(ap, location));

    if at_key_airport {
        if keyword.as_deref() == Some("RWY")
            && ["CLSD", "DECLARED DIST", "THR DSPLCD", "FICON"]
                .iter()
                .any(|needle| text.contains(needle))
        {
            return BriefingSeverity::Caution;
        }
        if text.contains("FUEL") && (text.contains("NOT AVBL") || text.contains("U/S")) {
            return BriefingSeverity::Caution;
        }
        if is_procedure_notam(&text) && context.flight_rules != Some(BriefingFlightRules::Vfr) {
            return BriefingSeverity::Caution;
        }
    }
    if keyword.as_deref() == Some("AIRSPACE") || is_airspace_notam_section(section) {
        return BriefingSeverity::Caution;
    }
    if keyword.as_deref() == Some("NAV") && context.flight_rules != Some(BriefingFlightRules::Vfr) {
        return BriefingSeverity::Caution;
    }
    if is_informational_notam_section(section) {
        return BriefingSeverity::Info;
    }
    if keyword.is_some() || record.get("geometry").and_then(Value::as_object).is_some() {
        return BriefingSeverity::Advisory;
    }
    BriefingSeverity::Info
}

/// True when uppercase NOTAM text references an instrument procedure (`IAP`, `SID`, `STAR`, `ODP`, `FI/T`, `FI/P`).
#[must_use]
pub fn is_procedure_notam(upper_text: &str) -> bool {
    if upper_text.contains("FI/T") || upper_text.contains("FI/P") {
        return true;
    }
    upper_text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| matches!(tok, "IAP" | "SID" | "STAR" | "ODP"))
}

/// Normalizes `RWY_NOTAM_KEYWORD` -> `RWY`.
#[must_use]
pub fn normalized_keyword(raw: Option<&Value>) -> Option<String> {
    let raw_str = raw.and_then(Value::as_str)?;
    if raw_str.is_empty() {
        return None;
    }
    Some(raw_str.replace("_NOTAM_KEYWORD", "").to_ascii_uppercase())
}

/// `KEWR` and `EWR` refer to the same airport.
#[must_use]
pub fn same_airport(lhs: &str, rhs: &str) -> bool {
    let a = lhs.to_ascii_uppercase();
    let b = rhs.to_ascii_uppercase();
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a == b || format!("K{a}") == b || a == format!("K{b}")
}

fn build_notam_item(
    rec: &Value,
    id: &str,
    category: BriefingHazardCategory,
    severity: BriefingSeverity,
    sections: Vec<String>,
) -> BriefingAttentionItem {
    let loc = rec
        .get("notamLocation")
        .and_then(Value::as_str)
        .unwrap_or("");
    let num = rec.get("notamNumber").and_then(Value::as_str).unwrap_or("");
    let plain = decode_html_entities(
        rec.get("notamTextPlainText")
            .and_then(Value::as_str)
            .or_else(|| rec.get("plainText").and_then(Value::as_str))
            .or_else(|| rec.get("encodedText").and_then(Value::as_str))
            .unwrap_or("NOTAM"),
    );
    let encoded = decode_html_entities(
        rec.get("notamTextEncoded")
            .and_then(Value::as_str)
            .or_else(|| rec.get("encodedText").and_then(Value::as_str))
            .unwrap_or(&plain),
    );
    let summary = summary_of(&plain, &encoded);
    let geom = parse_geometry(rec.get("geometry"));
    let center = centroid(geom.as_ref());
    let title = if let Some(rest) = id.strip_prefix('!') {
        rest.to_owned()
    } else if id.contains(' ') {
        id.to_owned()
    } else if num.is_empty() {
        format!("{loc} NOTAM")
    } else {
        format!("{loc} \u{00b7} {num}")
    };
    BriefingAttentionItem {
        id: id.to_owned(),
        category,
        severity,
        code: loc.to_owned(),
        title,
        summary,
        encoded_text: encoded,
        plain_text: plain,
        flight_category: None,
        latitude_deg: center.map(|c| c.0),
        longitude_deg: center.map(|c| c.1),
        geometry: geom,
        altitude_label: None,
        notam_keyword: normalized_keyword(rec.get("notamKeyword")),
        sections,
        altitude: None,
        passing: None,
        effective: parse_effective(Some(rec)),
    }
}

/// Flight Service's plain wording, or the decoded text where it sent none.
fn summary_of(plain: &str, encoded: &str) -> String {
    if plain.trim() == encoded.trim() {
        truncated(&notice_words(encoded), 170)
    } else {
        truncated(plain, 170)
    }
}

/// Parses `uoa` (`uasOperatingAreaList`) entries.
#[must_use]
pub fn parse_uoas(section: Option<&Value>) -> Vec<BriefingAttentionItem> {
    let Some(map) = section.and_then(Value::as_object) else {
        return Vec::new();
    };
    if map.get("isEmpty").and_then(Value::as_bool) == Some(true) {
        return Vec::new();
    }
    let Some(list) = map.get("uasOperatingAreaList").and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .enumerate()
        .map(|(idx, entry)| {
            let text_obj = entry.get("text").and_then(Value::as_object);
            let encoded = decode_html_entities(
                text_obj
                    .and_then(|t| t.get("encodedText"))
                    .and_then(Value::as_str)
                    .unwrap_or(""),
            );
            let plain = decode_html_entities(
                text_obj
                    .and_then(|t| t.get("plainText"))
                    .and_then(Value::as_str)
                    .unwrap_or(&encoded),
            );
            let geom = parse_uoa_geometry(entry.get("geometry"));
            let center = centroid(geom.as_ref());
            let altitude = parse_altitude(entry.get("altitudeRange"));
            let id = uoa_notam_id(&encoded).unwrap_or_else(|| format!("uoa-{idx}"));
            let loc = if let Some(rest) = id.strip_prefix('!') {
                rest.split(' ').next().unwrap_or("UOA").to_owned()
            } else {
                "UOA".to_owned()
            };
            let title = if id.starts_with('!') {
                let tail = id.split(' ').nth(1).unwrap_or("");
                format!("{loc} \u{00b7} {tail} UAS area")
            } else {
                "UAS operating area".to_owned()
            };
            BriefingAttentionItem {
                id,
                category: BriefingHazardCategory::Notam,
                severity: BriefingSeverity::Caution,
                code: loc,
                title,
                summary: summary_of(&plain, &encoded),
                encoded_text: encoded,
                plain_text: plain,
                flight_category: None,
                latitude_deg: center.map(|c| c.0),
                longitude_deg: center.map(|c| c.1),
                geometry: geom,
                altitude_label: altitude.as_ref().map(ToOwned::to_owned).map(|a| a.label()),
                notam_keyword: Some("AIRSPACE".to_owned()),
                sections: vec!["uoa".to_owned()],
                altitude,
                passing: parse_passing(entry),
                effective: parse_effective(entry.get("ngbSummarizationInformation")),
            }
        })
        .collect()
}

/// Extracts `!TEB 11/133` from UOA text carrying `TEB_11/133`.
#[must_use]
pub fn uoa_notam_id(text: &str) -> Option<String> {
    for raw_tok in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '/') {
        let Some((loc, num)) = raw_tok.split_once('_') else {
            continue;
        };
        if !(3..=4).contains(&loc.len())
            || !loc
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            continue;
        }
        let Some((a, b)) = num.split_once('/') else {
            continue;
        };
        if (1..=2).contains(&a.len())
            && (1..=4).contains(&b.len())
            && a.bytes().all(|ch| ch.is_ascii_digit())
            && b.bytes().all(|ch| ch.is_ascii_digit())
        {
            return Some(format!("!{loc} {num}"));
        }
    }
    None
}

/// Merges `uoa` items into NOTAMs with matching IDs.
#[must_use]
pub fn merge_uoas(
    uoas: Vec<BriefingAttentionItem>,
    mut notams: Vec<BriefingAttentionItem>,
) -> Vec<BriefingAttentionItem> {
    let mut index: HashMap<String, usize> = HashMap::with_capacity(notams.len());
    for (idx, item) in notams.iter().enumerate() {
        index.entry(item.id.clone()).or_insert(idx);
    }
    for uoa in uoas {
        if let Some(&pos) = index.get(&uoa.id)
            && let Some(slot) = notams.get_mut(pos)
        {
            merge_uoa_into(slot, &uoa);
        } else {
            index.insert(uoa.id.clone(), notams.len());
            notams.push(uoa);
        }
    }
    notams
}

fn merge_uoa_into(target: &mut BriefingAttentionItem, uoa: &BriefingAttentionItem) {
    let mut seen: BTreeSet<String> = target.sections.iter().cloned().collect();
    for s in &uoa.sections {
        if seen.insert(s.clone()) {
            target.sections.push(s.clone());
        }
    }
    if uoa.geometry.is_some() {
        target.geometry = uoa.geometry.clone();
    }
    if uoa.latitude_deg.is_some() {
        target.latitude_deg = uoa.latitude_deg;
    }
    if uoa.longitude_deg.is_some() {
        target.longitude_deg = uoa.longitude_deg;
    }
    if uoa.altitude.is_some() {
        target.altitude = uoa.altitude.clone();
        target.altitude_label = uoa.altitude_label.clone();
    }
    if uoa.passing.is_some() {
        target.passing = uoa.passing.clone();
    }
    if target.effective.is_none() {
        target.effective = uoa.effective.clone();
    }
}
