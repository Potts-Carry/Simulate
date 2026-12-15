//! Deterministic tour builder, token-budgeted short-key prompt & Draft 2020-12 Schema, and post-validator.

use crate::models::{
    BriefingAttentionItem, BriefingCameraPreset, BriefingFlightPhase, BriefingFlightTour,
    BriefingHazardCategory, BriefingPlanPromptBundle, BriefingProjectedItem, BriefingSeverity,
    BriefingShortKeyMapping, BriefingStopAnchor, BriefingTourProvenance, BriefingTourStop,
    RawTourStopDraft,
};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Builds a 0 ms deterministic chronological tour covering every `.warning` & `.caution` item.
#[must_use]
pub fn build_deterministic_tour(
    briefing_id: &str,
    title: &str,
    projected: &[BriefingProjectedItem],
    fallback_reason: Option<String>,
) -> BriefingFlightTour {
    let mut actionable: Vec<&BriefingProjectedItem> = projected
        .iter()
        .filter(|p| p.item.severity.must_show_individually())
        .collect();
    if actionable.is_empty() {
        actionable = projected
            .iter()
            .filter(|p| p.item.severity != BriefingSeverity::Info)
            .take(6)
            .collect();
    }
    actionable.sort_by(|a, b| compare_projected(a, b));

    let stops: Vec<BriefingTourStop> = actionable
        .into_iter()
        .enumerate()
        .map(|(idx, p)| stop_from_single_item(format!("det-{}", idx.wrapping_add(1)), p))
        .collect();

    let warn_count = projected
        .iter()
        .filter(|p| p.item.severity == BriefingSeverity::Warning)
        .count();
    let caution_count = projected
        .iter()
        .filter(|p| p.item.severity == BriefingSeverity::Caution)
        .count();

    let overall = if stops.is_empty() {
        format!("{title}: Clear along briefed route — no active TFRs or caution items.")
    } else {
        format!(
            "{title}: {warn_count} warning and {caution_count} caution hazards ordered along the route ({} tour stops).",
            stops.len()
        )
    };

    BriefingFlightTour {
        briefing_id: briefing_id.to_owned(),
        provenance: BriefingTourProvenance::Deterministic,
        overall_briefing: overall,
        stops,
        fallback_reason,
    }
}

/// Packages short-key (`B1..Bn`) candidates, Draft 2020-12 JSON Schema, and 0 ms fallback tour.
#[must_use]
pub fn build_prompt_bundle(
    briefing_id: &str,
    title: &str,
    projected: &[BriefingProjectedItem],
    max_candidates: usize,
) -> BriefingPlanPromptBundle {
    let candidates = select_candidates(projected, max_candidates);
    let mut short_keys = Vec::with_capacity(candidates.len());
    let mut key_mappings = Vec::with_capacity(candidates.len());
    let mut lines = Vec::with_capacity(candidates.len());

    for (idx, p) in candidates.iter().enumerate() {
        let key = format!("B{}", idx.wrapping_add(1));
        short_keys.push(key.clone());
        key_mappings.push(BriefingShortKeyMapping {
            short_key: key.clone(),
            item_id: p.item.id.clone(),
        });
        let along = p
            .along_track_nm
            .map_or_else(|| "-".to_owned(), |d| format!("{d:.0}NM"));
        let badges = p.factual_badges.join(", ");
        let preset = default_camera_preset(p);
        lines.push(format!(
            "{key} | phase={} | sev={} | along={along} | preset={} | badges=[{badges}] | title={} | detail={}",
            p.phase.short_tag(),
            p.item.severity.as_str().to_ascii_uppercase(),
            preset_wire_name(preset),
            p.item.title,
            crate::ngb::geometry::truncated(&p.item.summary, 110)
        ));
    }

    let system_instructions = String::from(
        "You are an aviation flight briefing copilot. Respond strictly in concise standard English aviation phraseology. Group related hazards along the flight timeline into clear chronological stops, cite ONLY valid short keys (B1..Bn), NEVER invent coordinates, runways, frequencies, or identifiers, and NEVER drop any WARNING or CAUTION item.",
    );
    let user_prompt = format!(
        "Route/Area: {title}\nActionable briefing candidates (chronological order):\n{}\nGenerate overallBriefing and chronological tour stops referencing only B1..Bn.",
        lines.join("\n")
    );
    let json_schema = build_tour_json_schema(&short_keys);
    let fallback_tour = build_deterministic_tour(briefing_id, title, projected, None);

    BriefingPlanPromptBundle {
        briefing_id: briefing_id.to_owned(),
        system_instructions,
        user_prompt,
        short_keys,
        key_mappings,
        json_schema,
        fallback_tour,
    }
}

/// Validates raw LLM stops, resolves short keys -> real IDs, recomputes authoritative fields,
/// strips hallucinated IDs, and restores any omitted `.warning`/`.caution` items.
#[must_use]
pub fn validate_and_ground_tour(
    briefing_id: &str,
    title: &str,
    provenance: BriefingTourProvenance,
    overall_briefing: &str,
    raw_stops: &[RawTourStopDraft],
    key_mappings: &[BriefingShortKeyMapping],
    projected: &[BriefingProjectedItem],
) -> BriefingFlightTour {
    let lookup = build_lookup_tables(key_mappings, projected);
    let mut grounded = Vec::new();
    let mut covered_ids: HashSet<String> = HashSet::new();

    for (idx, raw) in raw_stops.iter().enumerate() {
        if let Some(stop) = ground_one_stop(idx, raw, &lookup, &mut covered_ids) {
            grounded.push(stop);
        }
    }

    for item_proj in projected {
        if item_proj.item.severity.must_show_individually()
            && !covered_ids.contains(&item_proj.item.id)
        {
            let next_num = grounded.len().wrapping_add(1);
            grounded.push(stop_from_single_item(format!("guarded-{next_num}"), item_proj));
            covered_ids.insert(item_proj.item.id.clone());
        }
    }

    grounded.sort_by(compare_stops);
    if grounded.is_empty() {
        return build_deterministic_tour(
            briefing_id,
            title,
            projected,
            Some("Model produced no valid grounded stops; fell back to deterministic tour.".to_owned()),
        );
    }

    let trimmed_overall = overall_briefing.trim();
    let overall = if trimmed_overall.is_empty() {
        build_deterministic_tour(briefing_id, title, projected, None).overall_briefing
    } else {
        crate::ngb::geometry::truncated(trimmed_overall, 280)
    };

    BriefingFlightTour {
        briefing_id: briefing_id.to_owned(),
        provenance,
        overall_briefing: overall,
        stops: grounded,
        fallback_reason: None,
    }
}

struct ProjectionLookup<'a> {
    short_to_id: HashMap<String, &'a str>,
    by_id: HashMap<&'a str, &'a BriefingProjectedItem>,
}

fn build_lookup_tables<'a>(
    key_mappings: &'a [BriefingShortKeyMapping],
    projected: &'a [BriefingProjectedItem],
) -> ProjectionLookup<'a> {
    let mut short_to_id = HashMap::with_capacity(key_mappings.len());
    for m in key_mappings {
        short_to_id.insert(m.short_key.to_ascii_uppercase(), m.item_id.as_str());
    }
    let mut by_id = HashMap::with_capacity(projected.len());
    for p in projected {
        by_id.insert(p.item.id.as_str(), p);
    }
    ProjectionLookup { short_to_id, by_id }
}

fn ground_one_stop(
    idx: usize,
    raw: &RawTourStopDraft,
    lookup: &ProjectionLookup<'_>,
    covered_ids: &mut HashSet<String>,
) -> Option<BriefingTourStop> {
    let mut bound: Vec<&BriefingProjectedItem> = Vec::new();
    let mut stop_seen: HashSet<String> = HashSet::new();
    for raw_ref in &raw.item_ids {
        let trimmed = raw_ref.trim();
        let resolved = lookup
            .short_to_id
            .get(&trimmed.to_ascii_uppercase())
            .copied()
            .unwrap_or(trimmed);
        if let Some(&proj) = lookup.by_id.get(resolved)
            && stop_seen.insert(proj.item.id.clone())
        {
            bound.push(proj);
            covered_ids.insert(proj.item.id.clone());
        }
    }
    let primary = *bound.iter().min_by_key(|p| p.item.severity)?;
    let max_severity = primary.item.severity;
    let phase = BriefingFlightPhase::from_str_loose(&raw.phase).unwrap_or(primary.phase);
    let preset = BriefingCameraPreset::from_str_loose(&raw.camera_preset)
        .unwrap_or_else(|| default_camera_preset(primary));
    let item_ids: Vec<String> = bound.iter().map(|p| p.item.id.clone()).collect();
    let badges = merge_badges(&bound);
    let anchor = bound.iter().find_map(|p| p.anchor.as_ref());
    let along = bound.iter().filter_map(|p| p.along_track_nm).min_by(f64::total_cmp);

    let title = if raw.title.trim().is_empty() {
        primary.item.title.clone()
    } else {
        crate::ngb::geometry::truncated(raw.title.trim(), 72)
    };
    let takeaway = if raw.pilot_takeaway.trim().is_empty() {
        primary.item.summary.clone()
    } else {
        crate::ngb::geometry::truncated(raw.pilot_takeaway.trim(), 220)
    };

    Some(BriefingTourStop {
        id: format!("stop-{}", idx.wrapping_add(1)),
        phase,
        title,
        pilot_takeaway: takeaway,
        item_ids,
        max_severity,
        factual_badges: badges,
        focus_latitude_deg: anchor.map(|a| a.latitude_deg),
        focus_longitude_deg: anchor.map(|a| a.longitude_deg),
        focus_radius_nm: anchor.and_then(|a| a.radius_nm),
        preferred_bearing_deg: anchor.and_then(|a| a.preferred_bearing_deg),
        camera_preset: preset,
        along_track_nm: along,
    })
}

fn select_candidates<'a>(
    projected: &'a [BriefingProjectedItem],
    max_candidates: usize,
) -> Vec<&'a BriefingProjectedItem> {
    let limit = max_candidates.max(8);
    let mut must: Vec<&'a BriefingProjectedItem> = projected
        .iter()
        .filter(|p| p.item.severity.must_show_individually())
        .collect();
    must.sort_by(|a, b| compare_projected(a, b));

    let mut advisory: Vec<&'a BriefingProjectedItem> = projected
        .iter()
        .filter(|p| p.item.severity == BriefingSeverity::Advisory)
        .collect();
    advisory.sort_by(|a, b| compare_projected(a, b));

    must.extend(advisory);
    must.truncate(limit);
    must
}

fn stop_from_single_item(id: String, p: &BriefingProjectedItem) -> BriefingTourStop {
    let anchor: Option<&BriefingStopAnchor> = p.anchor.as_ref();
    let takeaway = build_deterministic_takeaway(&p.item, anchor, p.altitude_conflict);
    BriefingTourStop {
        id,
        phase: p.phase,
        title: p.item.title.clone(),
        pilot_takeaway: takeaway,
        item_ids: vec![p.item.id.clone()],
        max_severity: p.item.severity,
        factual_badges: p.factual_badges.clone(),
        focus_latitude_deg: anchor.map(|a| a.latitude_deg),
        focus_longitude_deg: anchor.map(|a| a.longitude_deg),
        focus_radius_nm: anchor.and_then(|a| a.radius_nm),
        preferred_bearing_deg: anchor.and_then(|a| a.preferred_bearing_deg),
        camera_preset: default_camera_preset(p),
        along_track_nm: p.along_track_nm,
    }
}

fn build_deterministic_takeaway(
    item: &BriefingAttentionItem,
    anchor: Option<&BriefingStopAnchor>,
    alt_conflict: bool,
) -> String {
    let mut prefix = Vec::new();
    if let Some(anch) = anchor
        && let Some(rwy) = &anch.matched_runway_label
    {
        prefix.push(format!("RWY {rwy}"));
    }
    if alt_conflict {
        prefix.push("intersects planned cruise altitude".to_owned());
    }
    let lead = if prefix.is_empty() {
        String::new()
    } else {
        format!("[{}] ", prefix.join("; "))
    };
    crate::ngb::geometry::truncated(&format!("{lead}{}", item.summary), 200)
}

fn merge_badges(items: &[&BriefingProjectedItem]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for &p in items {
        for b in &p.factual_badges {
            if seen.insert(b.clone()) {
                out.push(b.clone());
            }
        }
    }
    out.truncate(6);
    out
}

fn default_camera_preset(p: &BriefingProjectedItem) -> BriefingCameraPreset {
    if p.anchor.as_ref().is_some_and(|a| a.is_runway_anchor)
        || p.item.category == BriefingHazardCategory::ClosedUnsafeNotam
    {
        return BriefingCameraPreset::RunwayDetail;
    }
    match p.item.category {
        BriefingHazardCategory::WeatherAdvisory => BriefingCameraPreset::WeatherWide,
        BriefingHazardCategory::Tfr | BriefingHazardCategory::Metar => {
            BriefingCameraPreset::AirspaceOverview
        }
        _ => BriefingCameraPreset::Corridor3D,
    }
}

fn preset_wire_name(preset: BriefingCameraPreset) -> &'static str {
    match preset {
        BriefingCameraPreset::RunwayDetail => "runwayDetail",
        BriefingCameraPreset::Corridor3D => "corridor3D",
        BriefingCameraPreset::AirspaceOverview => "airspaceOverview",
        BriefingCameraPreset::WeatherWide => "weatherWide",
    }
}

fn compare_projected(a: &BriefingProjectedItem, b: &BriefingProjectedItem) -> std::cmp::Ordering {
    a.phase
        .sort_order()
        .cmp(&b.phase.sort_order())
        .then_with(|| match (a.along_track_nm, b.along_track_nm) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        })
        .then_with(|| a.item.severity.cmp(&b.item.severity))
        .then_with(|| a.item.title.cmp(&b.item.title))
}

fn compare_stops(a: &BriefingTourStop, b: &BriefingTourStop) -> std::cmp::Ordering {
    a.phase
        .sort_order()
        .cmp(&b.phase.sort_order())
        .then_with(|| match (a.along_track_nm, b.along_track_nm) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        })
        .then_with(|| a.max_severity.cmp(&b.max_severity))
}

fn build_tour_json_schema(short_keys: &[String]) -> Value {
    let key_schema = if short_keys.is_empty() {
        json!({ "type": "string" })
    } else {
        json!({ "type": "string", "enum": short_keys })
    };
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "additionalProperties": false,
        "required": ["overallBriefing", "stops"],
        "properties": {
            "overallBriefing": { "type": "string" },
            "stops": {
                "type": "array",
                "minItems": 1,
                "maxItems": 10,
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["phase", "title", "pilotTakeaway", "itemIds", "cameraPreset"],
                    "properties": {
                        "phase": {
                            "type": "string",
                            "enum": ["departure", "climb", "enroute", "descent", "approach", "destination"]
                        },
                        "title": { "type": "string" },
                        "pilotTakeaway": { "type": "string" },
                        "itemIds": {
                            "type": "array",
                            "minItems": 1,
                            "items": key_schema
                        },
                        "cameraPreset": {
                            "type": "string",
                            "enum": ["runwayDetail", "corridor3D", "airspaceOverview", "weatherWide"]
                        }
                    }
                }
            }
        }
    })
}
