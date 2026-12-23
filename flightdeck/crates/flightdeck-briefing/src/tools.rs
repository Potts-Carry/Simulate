//! Model-agnostic JSON tool executor and zero-model deterministic Q&A responder.

use crate::anchor::extract_factual_badges;
use crate::models::{
    BriefingAssistantFallbackReply, BriefingCameraPreset, BriefingFlightPhase, BriefingGeoLookup,
    BriefingHazardCategory, BriefingProjectedItem, BriefingSeverity, BriefingShortKeyMapping,
    BriefingToolRequest, BriefingToolResponse,
};
use crate::ngb::geometry::truncated;
use crate::ngb::notam::same_airport;
use crate::runway::{
    assess_airport_runway_adequacy, is_runway_closure_item, is_special_security_airspace,
    is_tier0_projected,
};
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
    pub fn execute_json(
        &self,
        json_str: &str,
    ) -> Result<BriefingToolResponse, crate::BriefingError> {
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
                .then_with(|| is_tier0_projected(b.1, &[]).cmp(&is_tier0_projected(a.1, &[])))
        });

        if scored.is_empty() {
            return self.fallback_top_reply();
        }

        let top_hits: Vec<&BriefingProjectedItem> =
            scored.into_iter().take(5).map(|(_, p)| p).collect();
        let focused_item_id = top_hits
            .iter()
            .find(|p| p.anchor.is_some())
            .or(top_hits.first())
            .map(|p| p.item.id.clone());
        let referenced_item_ids: Vec<String> = top_hits.iter().map(|p| p.item.id.clone()).collect();
        let lines: Vec<String> = top_hits
            .iter()
            .map(|p| {
                let badges =
                    extract_factual_badges(&p.item, p.anchor.as_ref(), p.altitude_conflict);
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

        let mut matches: Vec<&BriefingProjectedItem> = self
            .projected
            .iter()
            .filter(|p| {
                matches_query_filters(
                    p,
                    phase_filter,
                    max_sev,
                    cat_lower.as_deref(),
                    kw_upper.as_deref(),
                    altitude_ft,
                )
            })
            .collect();

        matches.sort_by(|a, b| {
            let a_t0 = is_special_security_airspace(&a.item)
                || is_runway_closure_item(&a.item, &a.item.encoded_text.to_ascii_uppercase());
            let b_t0 = is_special_security_airspace(&b.item)
                || is_runway_closure_item(&b.item, &b.item.encoded_text.to_ascii_uppercase());
            b_t0.cmp(&a_t0)
                .then_with(|| a.item.severity.cmp(&b.item.severity))
                .then_with(|| a.phase.sort_order().cmp(&b.phase.sort_order()))
        });
        matches.truncate(20);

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
                    "{} | {} | {} | {}",
                    p.item.id,
                    p.phase.short_tag(),
                    p.item.severity.as_str().to_ascii_uppercase(),
                    truncated(&p.item.summary, 78)
                )
            })
            .collect();
        BriefingToolResponse {
            output_text: lines.join("\n"),
            focused_item_id: None,
            focused_preset: None,
        }
    }

    fn fallback_top_reply(&self) -> BriefingAssistantFallbackReply {
        let top: Vec<&BriefingProjectedItem> = self
            .projected
            .iter()
            .filter(|p| p.item.severity.must_show_individually())
            .take(4)
            .collect();
        if top.is_empty() {
            return BriefingAssistantFallbackReply {
                text: "Nothing in this briefing matches the question, and it holds no warnings or cautions. The list shows its other notices."
                    .to_owned(),
                focused_item_id: None,
                referenced_item_ids: Vec::new(),
            };
        }
        let bullets: Vec<String> = top
            .iter()
            .map(|p| {
                format!(
                    "- [{}] {}: {}",
                    p.item.severity.as_str().to_ascii_uppercase(),
                    p.item.title,
                    p.item.summary
                )
            })
            .collect();
        BriefingAssistantFallbackReply {
            text: format!(
                "Nothing in this briefing matches the question. Its most serious items:\n{}",
                bullets.join("\n")
            ),
            focused_item_id: top.first().map(|p| p.item.id.clone()),
            referenced_item_ids: top.iter().map(|p| p.item.id.clone()).collect(),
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
        let raw_items: Vec<_> = self.projected.iter().map(|p| p.item.clone()).collect();
        let adequacy = assess_airport_runway_adequacy(airport_code, &raw_items, self.lookup, None);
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
        if let Some(adeq) = adequacy {
            parts.push(adeq.summary);
        }
        if airport_notams.is_empty() {
            parts.push("No NOTAM/weather items on file for this airport.".to_owned());
        } else {
            for p in airport_notams.iter().take(10) {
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

fn matches_query_filters(
    p: &BriefingProjectedItem,
    phase: Option<BriefingFlightPhase>,
    max_sev: Option<BriefingSeverity>,
    cat: Option<&str>,
    kw: Option<&str>,
    altitude_ft: Option<i32>,
) -> bool {
    if let Some(ph) = phase
        && p.phase != ph
    {
        return false;
    }
    if let Some(cap) = max_sev
        && p.item.severity > cap
    {
        return false;
    }
    if let Some(cat_str) = cat
        && !matches_category(p, cat_str)
    {
        return false;
    }
    if let Some(kw_str) = kw
        && !item_contains_kw(p, kw_str)
    {
        return false;
    }
    if let Some(alt) = altitude_ft
        && !crate::anchor::has_altitude_conflict(&p.item, Some(alt))
    {
        return false;
    }
    true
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

fn matches_category(p: &BriefingProjectedItem, raw: &str) -> bool {
    let cat = p.item.category;
    match raw {
        "tfr" | "sfra" | "security" => {
            cat == BriefingHazardCategory::Tfr || is_special_security_airspace(&p.item)
        }
        "closed" | "ddntm" => {
            cat == BriefingHazardCategory::ClosedUnsafeNotam
                || is_runway_closure_item(&p.item, &p.item.encoded_text.to_ascii_uppercase())
        }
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
    let enc_up = p.item.encoded_text.to_ascii_uppercase();
    let plain_up = p.item.plain_text.to_ascii_uppercase();
    if same_airport(kw_upper, &p.item.code)
        || p.item.title.to_ascii_uppercase().contains(kw_upper)
        || enc_up.contains(kw_upper)
        || plain_up.contains(kw_upper)
    {
        return true;
    }
    if (kw_upper.contains("CLOS") || kw_upper.contains("CLSD"))
        && (p.item.category == BriefingHazardCategory::ClosedUnsafeNotam || enc_up.contains("CLSD"))
    {
        return true;
    }
    if (kw_upper.contains("RUNWAY") || kw_upper.contains("RWY"))
        && (p.item.notam_keyword.as_deref() == Some("RWY") || enc_up.contains("RWY"))
    {
        return true;
    }
    if (kw_upper.contains("TFR") || kw_upper.contains("SFRA") || kw_upper.contains("FRZ"))
        && is_special_security_airspace(&p.item)
    {
        return true;
    }
    (kw_upper.contains("WEATHER") || kw_upper.contains("ICING") || kw_upper.contains("TURB"))
        && matches!(
            p.item.category,
            BriefingHazardCategory::WeatherAdvisory
                | BriefingHazardCategory::Metar
                | BriefingHazardCategory::Taf
                | BriefingHazardCategory::Pirep
        )
}

fn match_score(p: &BriefingProjectedItem, q_upper: &str, tokens: &[&str]) -> usize {
    let mut score = 0usize;
    let enc_up = p.item.encoded_text.to_ascii_uppercase();
    let hay = format!(
        "{} {} {enc_up} {}",
        p.item.code, p.item.title, p.item.plain_text
    )
    .to_ascii_uppercase();

    for &tok in tokens {
        if matches!(
            tok,
            "WHAT" | "ANY" | "ARE" | "THE" | "FOR" | "SHOW" | "ME" | "TELL"
        ) {
            continue;
        }
        if !p.item.code.is_empty() && same_airport(tok, &p.item.code) {
            score = score.wrapping_add(12);
        } else if hay.contains(tok) {
            score = score.wrapping_add(4);
        }
    }
    if (q_upper.contains("RUNWAY") || q_upper.contains("RWY") || q_upper.contains("CLOS"))
        && (p.item.category == BriefingHazardCategory::ClosedUnsafeNotam
            || is_runway_closure_item(&p.item, &enc_up))
    {
        score = score.wrapping_add(16);
    }
    if (q_upper.contains("TFR")
        || q_upper.contains("SFRA")
        || q_upper.contains("DC")
        || q_upper.contains("FRZ"))
        && is_special_security_airspace(&p.item)
    {
        score = score.wrapping_add(16);
    }
    if q_upper.contains("DESTINATION") && p.phase == BriefingFlightPhase::Destination {
        score = score.wrapping_add(10);
    }
    if (q_upper.contains("METAR") || q_upper.contains("TAF"))
        && matches!(
            p.item.category,
            BriefingHazardCategory::Metar | BriefingHazardCategory::Taf
        )
    {
        score = score.wrapping_add(12);
    }
    if (q_upper.contains("WEATHER")
        || q_upper.contains("ICING")
        || q_upper.contains("TURB")
        || q_upper.contains("SIGMET"))
        && matches!(
            p.item.category,
            BriefingHazardCategory::WeatherAdvisory
                | BriefingHazardCategory::Metar
                | BriefingHazardCategory::Taf
                | BriefingHazardCategory::Pirep
        )
    {
        score = score.wrapping_add(8);
    }
    score
}
