//! What a briefing adds to the weather on the map: its observations and its advisory areas.

use serde_json::{Value, json};

use crate::models::{BriefingAttentionItem, BriefingHazardCategory};
use crate::ngb::advisories::advisory_kind;

/// Corners a circular area is drawn with.
const CIRCLE_SEGMENTS: usize = 36;

/// The observations and advisory areas of `items`, as `{ "metars": […], "advisories": […] }` for the
/// weather store. `None` when there are neither.
///
/// The section an advisory was listed in says what it is. Its title does not: a "G-AIRMET" also
/// reads as an "AIRMET".
#[must_use]
pub fn weather_feed(items: &[BriefingAttentionItem]) -> Option<String> {
    let of = |category| items.iter().filter(move |item| item.category == category);
    let metars: Vec<Value> = of(BriefingHazardCategory::Metar).map(observation).collect();
    let advisories: Vec<Value> = of(BriefingHazardCategory::WeatherAdvisory)
        .filter_map(advisory)
        .collect();
    if metars.is_empty() && advisories.is_empty() {
        return None;
    }
    Some(json!({ "metars": metars, "advisories": advisories }).to_string())
}

fn observation(item: &BriefingAttentionItem) -> Value {
    let raw_text = if item.encoded_text.is_empty() {
        &item.plain_text
    } else {
        &item.encoded_text
    };
    json!({
        "station": item.code.trim().to_ascii_uppercase(),
        "rawText": raw_text,
        "lat": item.latitude_deg,
        "lon": item.longitude_deg,
        "flightCategory": item.flight_category,
        "obsMs": item.effective.as_ref().and_then(|window| unix_ms(window.start)),
    })
}

fn advisory(item: &BriefingAttentionItem) -> Option<Value> {
    let kind = item.sections.iter().find_map(|key| advisory_kind(key))?;
    let ring = item
        .geometry
        .as_ref()?
        .closed_polygon_ring_lon_lat(CIRCLE_SEGMENTS)?;
    let altitude = item.altitude.as_ref();
    let window = item.effective.as_ref();
    Some(json!({
        "id": item.id,
        "kind": kind.slug(),
        "ringLonLat": ring,
        "lowerFt": altitude.and_then(|range| range.lower_ft),
        "upperFt": altitude.and_then(|range| range.upper_ft),
        "datum": altitude.map(|range| range.datum),
        "startMs": window.and_then(|window| unix_ms(window.start)),
        "endMs": window.and_then(|window| unix_ms(window.end)),
    }))
}

fn unix_ms(unix_s: Option<f64>) -> Option<i64> {
    unix_s
        .filter(|seconds| seconds.is_finite())
        .map(|seconds| (seconds * 1_000.0) as i64)
}

#[cfg(test)]
mod tests;
