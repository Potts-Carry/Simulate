//! Model-agnostic JSON tool executor and zero-model deterministic Q&A responder.

use crate::anchor::extract_factual_badges;
use crate::models::{
    BriefingAssistantFallbackReply, BriefingCameraPreset, BriefingFlightPhase, BriefingGeoLookup,
    BriefingHazardCategory, BriefingProjectedItem, BriefingSeverity, BriefingShortKeyMapping,
    BriefingToolRequest, BriefingToolResponse,
};
use crate::ngb::notam::same_airport;
use std::collections::HashMap;

/// Stateful read-only tool executor bound to a parsed briefing and optional navdata lookup.
pub struct BriefingToolExecutor<'a> {
    projected: &'a [BriefingProjectedItem],
    short_to_id: HashMap<String, &'a str>,
    lookup: &'a dyn BriefingGeoLookup,
}

impl<'a> BriefingToolExecutor<'a> {
    /// Creates a new tool executor over `projected` items and `key_mappings`.
    #[must_use]
    pub fn new(
        projected: &'a [BriefingProjectedItem],
        key_mappings: &'a [BriefingShortKeyMapping],
        lookup: &'a dyn BriefingGeoLookup,
    ) -> Self {
        let mut short_to_id = HashMap::with_capacity(key_mappings.len());
        for m in key_mappings {
            short_to_id.insert(m.short_key.to_ascii_uppercase(), m.item_id.as_str());
        }
        Self {
            projected,
            short_to_id,
            lookup,
        }
    }

    /// Dispatches a strongly typed [`BriefingToolRequest`].
    #[must_use]
    pub fn execute(&self, request: &BriefingToolRequest) -> BriefingToolResponse {
        match request {
            BriefingToolRequest::QueryBriefingItems {
                phase,
                category,
                min_severity,
                keyword,
                altitude_ft,
            } => self.query_items(
                phase.as_deref(),
                category.as_deref(),
                min_severity.as_deref(),
                keyword.as_deref(),
                *altitude_ft,
            ),
            BriefingToolRequest::FocusBriefingItem {
                item_id,
                camera_preset,
            } => self.focus_item(item_id, camera_preset.as_deref()),
            BriefingToolRequest::InspectAirportRunways { airport_code } => {
                self.inspect_runways(airport_code)
            }
        }
    }

    /// Executes a tool call encoded as raw JSON (conforming to `BriefingToolRequest`).
    pub fn execute_json(&self, json_str: &str) -> Result<BriefingToolResponse, crate::BriefingError> {
        let req: BriefingToolRequest = serde_json::from_str(json_str)?;
        Ok(self.execute(&req))
    }

    /// Deterministic English answer when no AI model is active or available.
    #[must_use]
    pub fn deterministic_qa(&self, question: &str) -> BriefingAssistantFallbackReply {
        let q = question.to_ascii_uppercase();
        let tokens: Vec<&str> = q
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|t| t.len() >= 2)
            .collect();

        let mut scored: Vec<(usize, &BriefingProjectedItem)> = self
            .projected
            .iter()
            .filter_map(|p| {
                let score = match_score(p, &q, &tokens);
                (score > 0).then_some((score, p))
            })
            .collect();
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.item.severity.cmp(&b.1.item.severity))
        });

        if scored.is_empty() {
            let top: Vec<&BriefingProjectedItem> = self
                .projected
                .iter()
                .filter(|p| p.item.severity.must_show_individually())
                .take(3)
                .collect();
            if top.is_empty() {
                return BriefingAssistantFallbackReply {
                    text: "No hazards or caution items match your query in the active briefing.".to_owned(),
                    focused_item_id: None,
                    referenced_item_ids: Vec::new(),
                };
            }
            let bullets: Vec<String> = top
                .iter()
                .map(|p| format!("- [{}] {}: {}", p.item.severity.as_str().to_ascii_uppercase(), p.item.title, p.item.summary))
                .collect();
            return BriefingAssistantFallbackReply {
                text: format!("Top active briefing items:\n{}", bullets.join("\n")),
                focused_item_id: top.first().map(|p| p.item.id.clone()),
                referenced_item_ids: top.iter().map(|p| p.item.id.clone()).collect(),
            };
        }

        let top_hits: Vec<&BriefingProjectedItem> =
            scored.into_iter().take(4).map(|(_, p)| p).collect();
        let focused_item_id = top_hits
            .iter()
            .find(|p| p.anchor.is_some())
            .or(top_hits.first())
            .map(|p| p.item.id.clone());
        let referenced_item_ids: Vec<String> = top_hits.iter().map(|p| p.item.id.clone()).collect();
        let lines: Vec<String> = top_hits
            .iter()
            .map(|p| {
                let badges = extract_factual_badges(&p.item, p.anchor.as_ref(), p.altitude_conflict);
                format!(
                    "- [{}] {} ({}): {}",
                    p.item.severity.as_str().to_ascii_uppercase(),
                    p.item.title,
                    badges.join(", "),
                    p.item.summary
                )
            })
            .collect();

        BriefingAssistantFallbackReply {
            text: lines.join("\n"),
            focused_item_id,
            referenced_item_ids,
        }
    }

    fn query_items(
        &self,
        phase: Option<&str>,
        category: Option<&str>,
        min_severity: Option<&str>,
        keyword: Option<&str>,
        altitude_ft: Option<i32>,
    ) -> BriefingToolResponse {
        let phase_filter = phase.and_then(BriefingFlightPhase::from_str_loose);
        let max_sev = parse_min_severity(min_severity);
        let cat_lower = category.map(str::to_ascii_lowercase);
        let kw_upper = keyword.map(str::to_ascii_uppercase);

        let matches: Vec<&BriefingProjectedItem> = self
            .projected
            .iter()
            .filter(|p| {
                if let Some(ph) = phase_filter
                    && p.phase != ph
                {
                    return false;
                }
                if let Some(sev_cap) = max_sev
                    && p.item.severity > sev_cap
                {
                    return false;
                }
                if let Some(ref cat) = cat_lower
                    && !matches_category(p.item.category, cat)
                {
                    return false;
                }
                if let Some(ref kw) = kw_upper
                    && !item_contains_kw(p, kw)
                {
                    return false;
                }
                if let Some(alt) = altitude_ft
                    && !crate::anchor::has_altitude_conflict(&p.item, Some(alt))
                {
                    return false;
                }
                true
            })
            .take(12)
            .collect();

        if matches.is_empty() {
            return BriefingToolResponse {
                output_text: "No matching items in the active briefing.".to_owned(),
                focused_item_id: None,
                focused_preset: None,
            };
        }
        let lines: Vec<String> = matches
            .iter()
            .map(|p| {
                format!(
                    "{} | {} | {} | [{}] | {}",
                    p.item.id,
                    p.phase.short_tag(),
                    p.item.severity.as_str().to_ascii_uppercase(),
                    p.factual_badges.join(", "),
                    p.item.summary
                )
            })
            .collect();
        BriefingToolResponse {
            output_text: lines.join("\n"),
            focused_item_id: None,
            focused_preset: None,
        }
    }

    fn focus_item(&self, item_ref: &str, preset_str: Option<&str>) -> BriefingToolResponse {
        let resolved = self
            .short_to_id
            .get(&item_ref.trim().to_ascii_uppercase())
            .copied()
            .unwrap_or_else(|| item_ref.trim());
        let Some(found) = self.projected.iter().find(|p| p.item.id == resolved) else {
            return BriefingToolResponse {
                output_text: format!("Item '{item_ref}' does not exist in the active briefing."),
                focused_item_id: None,
                focused_preset: None,
            };
        };
        let preset = preset_str.and_then(BriefingCameraPreset::from_str_loose);
        let loc_note = found.anchor.as_ref().map_or_else(
            || "no spatial coordinates".to_owned(),
            |a| format!("{:.4}, {:.4}", a.latitude_deg, a.longitude_deg),
        );
        BriefingToolResponse {
            output_text: format!(
                "Focused {} ({}) at {loc_note}: {}",
                found.item.id, found.item.title, found.item.summary
            ),
            focused_item_id: Some(found.item.id.clone()),
            focused_preset: preset,
        }
    }

    fn inspect_runways(&self, airport_code: &str) -> BriefingToolResponse {
        let info = self.lookup.lookup_airport(airport_code);
        let airport_notams: Vec<&BriefingProjectedItem> = self
            .projected
            .iter()
            .filter(|p| same_airport(airport_code, &p.item.code))
            .collect();

        let mut parts = Vec::new();
        if let Some(ap) = info {
            let elev_ft = (ap.elevation_m * 3.280_84).round() as i32;
            parts.push(format!(
                "{} ({}) elev {} ft | runways: {}",
                ap.code,
                ap.name,
                elev_ft,
                ap.runways.join(", ")
            ));
        } else {
            parts.push(format!("Airport {airport_code} navdata not loaded."));
        }
        if airport_notams.is_empty() {
            parts.push("No NOTAM/weather items on file for this airport.".to_owned());
        } else {
            for p in airport_notams.iter().take(8) {
                parts.push(format!(
                    "- [{}] {}: {}",
                    p.item.severity.as_str().to_ascii_uppercase(),
                    p.item.id,
                    p.item.summary
                ));
            }
        }
        BriefingToolResponse {
            output_text: parts.join("\n"),
            focused_item_id: None,
            focused_preset: None,
        }
    }
}

fn parse_min_severity(raw: Option<&str>) -> Option<BriefingSeverity> {
    match raw?.trim().to_ascii_lowercase().as_str() {
        "warning" => Some(BriefingSeverity::Warning),
        "caution" => Some(BriefingSeverity::Caution),
        "advisory" => Some(BriefingSeverity::Advisory),
        "info" => Some(BriefingSeverity::Info),
        _ => None,
    }
}

fn matches_category(cat: BriefingHazardCategory, raw: &str) -> bool {
    match raw {
        "tfr" => cat == BriefingHazardCategory::Tfr,
        "closed" | "ddntm" => cat == BriefingHazardCategory::ClosedUnsafeNotam,
        "notam" => matches!(
            cat,
            BriefingHazardCategory::Notam
                | BriefingHazardCategory::ClosedUnsafeNotam
                | BriefingHazardCategory::Unclassified
        ),
        "weather" | "wx" | "advisory" => {
            matches!(
                cat,
                BriefingHazardCategory::WeatherAdvisory | BriefingHazardCategory::Pirep
            )
        }
        "metar" => cat == BriefingHazardCategory::Metar,
        "taf" => cat == BriefingHazardCategory::Taf,
        "pirep" => cat == BriefingHazardCategory::Pirep,
        _ => true,
    }
}

fn item_contains_kw(p: &BriefingProjectedItem, kw_upper: &str) -> bool {
    same_airport(kw_upper, &p.item.code)
        || p.item.title.to_ascii_uppercase().contains(kw_upper)
        || p.item.encoded_text.to_ascii_uppercase().contains(kw_upper)
        || p.item.plain_text.to_ascii_uppercase().contains(kw_upper)
}

fn match_score(p: &BriefingProjectedItem, q_upper: &str, tokens: &[&str]) -> usize {
    let mut score = 0usize;
    let hay = format!(
        "{} {} {} {}",
        p.item.code, p.item.title, p.item.encoded_text, p.item.plain_text
    )
    .to_ascii_uppercase();

    for &tok in tokens {
        if matches!(tok, "WHAT" | "ANY" | "ARE" | "THE" | "FOR" | "SHOW" | "ME" | "TELL") {
            continue;
        }
        if !p.item.code.is_empty() && same_airport(tok, &p.item.code) {
            score = score.wrapping_add(12);
        } else if hay.contains(tok) {
            score = score.wrapping_add(4);
        }
    }
    if (q_upper.contains("RUNWAY") || q_upper.contains("RWY") || q_upper.contains("CLOSED"))
        && (p.item.category == BriefingHazardCategory::ClosedUnsafeNotam
            || p.item.notam_keyword.as_deref() == Some("RWY"))
    {
        score = score.wrapping_add(8);
    }
    if q_upper.contains("TFR") && p.item.category == BriefingHazardCategory::Tfr {
        score = score.wrapping_add(8);
    }
    if (q_upper.contains("WEATHER") || q_upper.contains("ICING") || q_upper.contains("TURB") || q_upper.contains("SIGMET"))
        && matches!(
            p.item.category,
            BriefingHazardCategory::WeatherAdvisory | BriefingHazardCategory::Metar | BriefingHazardCategory::Taf | BriefingHazardCategory::Pirep
        )
    {
        score = score.wrapping_add(6);
    }
    if q_upper.contains("METAR") && p.item.category == BriefingHazardCategory::Metar {
        score = score.wrapping_add(8);
    }
    score
}
