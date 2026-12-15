//! Deterministic chapter tour builder, Tier-0 short-key prompt + Fact Sheet builder, and validator.

pub mod chapters;
pub mod summary;

use crate::models::{
    BriefingCameraPreset, BriefingFlightPhase, BriefingFlightTour, BriefingGeoLookup,
    BriefingPlanPromptBundle, BriefingProjectedItem, BriefingSeverity, BriefingShortKeyMapping,
    BriefingTourProvenance, BriefingTourStop, EmptyGeoLookup, RawTourStopDraft,
};
use crate::runway::{BriefingRunwayAdequacy, assess_airport_runway_adequacy};
use chapters::{bounds_for_projected, build_clustered_stops, build_sub_highlight_labels};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};
use summary::{build_fact_sheet, prioritize_candidates};

/// Builds a 0 ms deterministic chronological chapter tour covering every `.warning` & `.caution` item.
#[must_use]
pub fn build_deterministic_tour(
    briefing_id: &str,
    title: &str,
    projected: &[BriefingProjectedItem],
    fallback_reason: Option<String>,
) -> BriefingFlightTour {
    build_deterministic_tour_with_context(briefing_id, title, projected, &[], &[], fallback_reason)
}

fn build_deterministic_tour_with_context(
    briefing_id: &str,
    title: &str,
    projected: &[BriefingProjectedItem],
    key_airports: &[String],
    adequacy: &[BriefingRunwayAdequacy],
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
            .take(8)
            .collect();
    }

    let stops = if actionable.is_empty() {
        Vec::new()
    } else {
        build_clustered_stops(&actionable, key_airports, adequacy)
    };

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
            "{title}: {warn_count} warning and {caution_count} caution hazards grouped into {} guided chapters.",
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

/// Prepares short-key (`B1..Bn`) prompt + Schema + Fact Sheet without extra navdata adequacy context.
#[must_use]
pub fn build_prompt_bundle(
    briefing_id: &str,
    title: &str,
    projected: &[BriefingProjectedItem],
    max_candidates: usize,
) -> BriefingPlanPromptBundle {
    build_prompt_bundle_with_runways(
        briefing_id,
        title,
        projected,
        &[],
        None,
        &EmptyGeoLookup,
        max_candidates,
    )
}

/// Prepares Tier-0-protected short keys (`B1..Bn`), Draft 2020-12 Schema, compact Fact Sheet,
/// deterministic runway adequacy checks, and 0 ms fallback chapter tour.
#[must_use]
pub fn build_prompt_bundle_with_runways(
    briefing_id: &str,
    title: &str,
    projected: &[BriefingProjectedItem],
    key_airports: &[String],
    required_runway_ft: Option<i32>,
    lookup: &dyn BriefingGeoLookup,
    max_candidates: usize,
) -> BriefingPlanPromptBundle {
    let items: Vec<_> = projected.iter().map(|p| p.item.clone()).collect();
    let adequacy: Vec<BriefingRunwayAdequacy> = key_airports
        .iter()
        .filter_map(|ap| assess_airport_runway_adequacy(ap, &items, lookup, required_runway_ft))
        .collect();

    let candidates = prioritize_candidates(projected, key_airports, max_candidates);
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
        lines.push(format!(
            "{key} | phase={} | sev={} | along={along} | badges=[{badges}] | title={} | detail={}",
            p.phase.short_tag(),
            p.item.severity.as_str().to_ascii_uppercase(),
            p.item.title,
            crate::ngb::geometry::truncated(&p.item.summary, 95)
        ));
    }

    let fact_sheet = build_fact_sheet(title, projected, key_airports, &adequacy);
    let system_instructions = String::from(
        "You are an aviation flight briefing copilot. Respond strictly in concise standard English aviation phraseology. Keep weather overview, TFR/SFRA, and low-level UAS areas grouped into North-Up overview chapters (weatherWide or airspaceOverview), highlight runway closures separately (runwayDetail), cite ONLY B1..Bn, NEVER invent facts, and NEVER omit any TFR, SFRA, runway closure, or LIFR/IFR item.",
    );
    let user_prompt = format!(
        "{fact_sheet}\n\nPrioritized candidates (Tier-0 first):\n{}\nGroup related items into clear chapters referencing B1..Bn.",
        lines.join("\n")
    );
    let json_schema = build_tour_json_schema(&short_keys);
    let fallback_tour = build_deterministic_tour_with_context(
        briefing_id,
        title,
        projected,
        key_airports,
        &adequacy,
        None,
    );

    BriefingPlanPromptBundle {
        briefing_id: briefing_id.to_owned(),
        system_instructions,
        user_prompt,
        short_keys,
        key_mappings,
        json_schema,
        fallback_tour,
        fact_sheet,
        runway_adequacy: adequacy,
    }
}

/// Validates raw LLM stops, resolves short keys -> real IDs, recomputes authoritative geometry/bounds,
/// strips hallucinated IDs, and restores any omitted `.warning`/`.caution` items as clean chapters.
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

    let missing: Vec<&BriefingProjectedItem> = projected
        .iter()
        .filter(|p| p.item.severity.must_show_individually() && !covered_ids.contains(&p.item.id))
        .collect();
    if !missing.is_empty() {
        let recovered = build_clustered_stops(&missing, &[], &[]);
        for mut stop in recovered {
            stop.id = format!("guarded-{}", stop.id);
            grounded.push(stop);
        }
    }

    if grounded.is_empty() {
        return build_deterministic_tour(
            briefing_id,
            title,
            projected,
            Some(
                "Model produced no valid grounded stops; fell back to deterministic chapters."
                    .to_owned(),
            ),
        );
    }

    grounded.sort_by(|a, b| {
        a.phase
            .sort_order()
            .cmp(&b.phase.sort_order())
            .then_with(|| a.max_severity.cmp(&b.max_severity))
    });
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
    let force_north_up = !matches!(
        preset,
        BriefingCameraPreset::RunwayDetail | BriefingCameraPreset::Corridor3D
    );
    let bounds = if bound.len() > 1 || force_north_up {
        bounds_for_projected(&bound)
    } else {
        None
    };
    let anchor = bound.iter().find_map(|p| p.anchor.as_ref());
    let along = bound
        .iter()
        .filter_map(|p| p.along_track_nm)
        .min_by(f64::total_cmp);
    let sub_labels = if bound.len() > 1 {
        build_sub_highlight_labels(&bound)
    } else {
        Vec::new()
    };

    Some(BriefingTourStop {
        id: format!("stop-{}", idx.wrapping_add(1)),
        phase,
        title: if raw.title.trim().is_empty() {
            primary.item.title.clone()
        } else {
            crate::ngb::geometry::truncated(raw.title.trim(), 72)
        },
        pilot_takeaway: if raw.pilot_takeaway.trim().is_empty() {
            primary.item.summary.clone()
        } else {
            crate::ngb::geometry::truncated(raw.pilot_takeaway.trim(), 220)
        },
        item_ids: bound.iter().map(|p| p.item.id.clone()).collect(),
        max_severity,
        factual_badges: merge_badges(&bound),
        focus_latitude_deg: anchor.map(|a| a.latitude_deg),
        focus_longitude_deg: anchor.map(|a| a.longitude_deg),
        focus_radius_nm: anchor.and_then(|a| a.radius_nm),
        preferred_bearing_deg: if force_north_up {
            None
        } else {
            anchor.and_then(|a| a.preferred_bearing_deg)
        },
        camera_preset: preset,
        along_track_nm: along,
        focus_bounds: bounds,
        force_north_up,
        sub_highlight_labels: sub_labels,
    })
}

fn default_camera_preset(p: &BriefingProjectedItem) -> BriefingCameraPreset {
    if p.anchor.as_ref().is_some_and(|a| a.is_runway_anchor)
        || p.item.category == crate::models::BriefingHazardCategory::ClosedUnsafeNotam
    {
        return BriefingCameraPreset::RunwayDetail;
    }
    match p.item.category {
        crate::models::BriefingHazardCategory::WeatherAdvisory
        | crate::models::BriefingHazardCategory::Metar
        | crate::models::BriefingHazardCategory::Taf => BriefingCameraPreset::WeatherWide,
        _ => BriefingCameraPreset::AirspaceOverview,
    }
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
                "maxItems": 9,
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
