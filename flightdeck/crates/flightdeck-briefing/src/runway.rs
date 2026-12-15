//! Deterministic runway closure parsing, remaining runway adequacy, and Tier-0 security airspace checks.

use crate::anchor::extract_runway_token;
use crate::models::{
    BriefingAttentionItem, BriefingGeoLookup, BriefingHazardCategory, BriefingProjectedItem,
    BriefingRunwaySegment,
};
use crate::ngb::notam::same_airport;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Deterministic runway availability & remaining length assessment for a single airport.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BriefingRunwayAdequacy {
    /// Primary ICAO/FAA airport code.
    pub airport: String,
    /// Number of surveyed runways still usable (whole or remaining partial).
    pub open_runway_count: usize,
    /// Number of surveyed runways fully closed.
    pub closed_runway_count: usize,
    /// Longest open usable runway length in feet (`0` if all closed).
    pub longest_open_runway_ft: i32,
    /// Human-readable closed runway labels (e.g. `"15R/33L"` or `"17/35 (N 650 ft)"`).
    pub closed_runway_labels: Vec<String>,
    /// True when `longest_open_runway_ft >= required_ft` (if a required length was provided).
    pub meets_required_length: Option<bool>,
    /// Concise deterministic English summary line.
    pub summary: String,
}

/// Parsed runway closure extent extracted without regex or LLM.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParsedClosureExtent {
    /// Entire runway closed (`CLSD`).
    Whole,
    /// Partial closure shortening the runway by `length_ft` feet.
    Partial {
        /// Closed end/side token (`N`, `SW`, etc.).
        side: String,
        /// Closed portion in feet.
        length_ft: i32,
    },
}

/// True when a NOTAM/AIRSPACE item represents TFR or critical special security airspace
/// (DC SFRA / FRZ, National Defense Airspace, Prohibited, VIP movement).
#[must_use]
pub fn is_special_security_airspace(item: &BriefingAttentionItem) -> bool {
    if item.category == BriefingHazardCategory::Tfr {
        return true;
    }
    let upper =
        format!("{} {} {}", item.id, item.encoded_text, item.plain_text).to_ascii_uppercase();
    let security_terms = [
        "SFRA",
        "FRZ",
        "FLIGHT RESTRICTED ZONE",
        "SPECIAL SECURITY",
        "NATIONAL DEFENSE AIRSPACE",
        "VIP MOVEMENT",
        "TFR",
        "PROHIBITED AREA",
        "99.7",
        "FDC 0/0367",
        "FDC 9/139",
        "DCA 09/139",
    ];
    if security_terms.iter().any(|t| upper.contains(t)) {
        return true;
    }
    (item.code.eq_ignore_ascii_case("DCA")
        || item.code.eq_ignore_ascii_case("KDCA")
        || item.id.starts_with("!DCA"))
        && (upper.contains("AIRSPACE") || upper.contains("FLIGHT RESTRICTIONS"))
}

/// True when `item` represents a Tier-0 hazard that must never be dropped or buried.
#[must_use]
pub fn is_tier0_projected(p: &BriefingProjectedItem, key_airports: &[String]) -> bool {
    let item = &p.item;
    if is_special_security_airspace(item)
        || item.category == BriefingHazardCategory::ClosedUnsafeNotam
    {
        return true;
    }
    let upper = item.encoded_text.to_ascii_uppercase();
    let is_key = !item.code.is_empty() && key_airports.iter().any(|k| same_airport(k, &item.code));
    if is_key && is_runway_closure_item(item, &upper) {
        return true;
    }
    if item.category == BriefingHazardCategory::Metar
        && is_key
        && matches!(item.flight_category.as_deref(), Some("LIFR" | "IFR"))
    {
        return true;
    }
    item.category == BriefingHazardCategory::Pirep && item.sections.iter().any(|s| s == "uua")
}

/// True when `item` indicates a closed runway (`ddntm` or `RWY ... CLSD`).
#[must_use]
pub fn is_runway_closure_item(item: &BriefingAttentionItem, upper_encoded: &str) -> bool {
    if item.notam_keyword.as_deref() == Some("RWY") && upper_encoded.contains("CLSD") {
        return true;
    }
    item.category == BriefingHazardCategory::ClosedUnsafeNotam
        && upper_encoded.contains("RWY")
        && upper_encoded.contains("CLSD")
}

/// Parses runway token and closure extent (`Whole` vs `Partial`) from NOTAM text.
#[must_use]
pub fn parse_runway_closure_extent(
    item: &BriefingAttentionItem,
) -> Option<(String, ParsedClosureExtent)> {
    let upper = item.encoded_text.to_ascii_uppercase();
    if !upper.contains("CLSD") || upper.contains("CLSD TO XNG") {
        return None;
    }
    let token = extract_runway_token(&upper).or_else(|| extract_runway_token(&item.plain_text))?;
    if !token.contains('/') {
        return None;
    }
    let parts: Vec<&str> = upper.split_whitespace().collect();
    for (idx, &w) in parts.iter().enumerate() {
        if let Some(len_str) = w.strip_suffix("FT")
            && let Ok(len_ft) = len_str.parse::<i32>()
            && idx > 0
            && let Some(&side) = parts.get(idx.wrapping_sub(1))
            && matches!(side, "N" | "S" | "E" | "W" | "NE" | "NW" | "SE" | "SW")
        {
            return Some((
                token,
                ParsedClosureExtent::Partial {
                    side: side.to_owned(),
                    length_ft: len_ft,
                },
            ));
        }
    }
    Some((token, ParsedClosureExtent::Whole))
}

/// Computes deterministic remaining open runway lengths & adequacy against surveyed `runway_segments`.
#[must_use]
pub fn assess_airport_runway_adequacy(
    airport_code: &str,
    items: &[BriefingAttentionItem],
    lookup: &dyn BriefingGeoLookup,
    required_runway_ft: Option<i32>,
) -> Option<BriefingRunwayAdequacy> {
    let info = lookup.lookup_airport(airport_code)?;
    if info.runway_segments.is_empty() {
        return None;
    }
    let closures: Vec<(String, ParsedClosureExtent)> = items
        .iter()
        .filter(|i| same_airport(&info.code, &i.code))
        .filter_map(parse_runway_closure_extent)
        .collect();

    let mut closed_labels = BTreeSet::new();
    let mut open_count = 0usize;
    let mut closed_count = 0usize;
    let mut longest_open_ft = 0i32;

    for seg in &info.runway_segments {
        let total_ft = (seg.length_m * 3.280_84).round() as i32;
        let matching = closures
            .iter()
            .find(|(tok, _)| runway_matches_segment(tok, seg));
        match matching {
            None => {
                open_count = open_count.wrapping_add(1);
                longest_open_ft = longest_open_ft.max(total_ft);
            }
            Some((_, ParsedClosureExtent::Whole)) => {
                closed_count = closed_count.wrapping_add(1);
                closed_labels.insert(format!("{}/{}", seg.end_a, seg.end_b));
            }
            Some((_, ParsedClosureExtent::Partial { side, length_ft })) => {
                let remaining = total_ft.saturating_sub(*length_ft).max(0);
                if remaining > 0 {
                    open_count = open_count.wrapping_add(1);
                    longest_open_ft = longest_open_ft.max(remaining);
                } else {
                    closed_count = closed_count.wrapping_add(1);
                }
                closed_labels.insert(format!(
                    "{}/{} ({side} {length_ft} ft CLSD)",
                    seg.end_a, seg.end_b
                ));
            }
        }
    }

    let closed_list: Vec<String> = closed_labels.into_iter().collect();
    let meets_required = required_runway_ft.map(|req| longest_open_ft >= req);
    let closed_note = if closed_list.is_empty() {
        "none closed".to_owned()
    } else {
        format!("closed: {}", closed_list.join(", "))
    };
    let summary = format!(
        "{}: {open_count}/{} RWYs usable, longest {} ft ({closed_note})",
        info.code,
        info.runway_segments.len(),
        longest_open_ft
    );

    Some(BriefingRunwayAdequacy {
        airport: info.code,
        open_runway_count: open_count,
        closed_runway_count: closed_count,
        longest_open_runway_ft: longest_open_ft,
        closed_runway_labels: closed_list,
        meets_required_length: meets_required,
        summary,
    })
}

fn runway_matches_segment(token: &str, seg: &BriefingRunwaySegment) -> bool {
    let Some((a, b)) = token.split_once('/') else {
        return false;
    };
    let ea = seg.end_a.to_ascii_uppercase();
    let eb = seg.end_b.to_ascii_uppercase();
    (ea == a && eb == b) || (ea == b && eb == a)
}
