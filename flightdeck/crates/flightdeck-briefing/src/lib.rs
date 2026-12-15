//! Deterministic Leidos NGB briefing parser, §5.7 grader, spatial anchor, tour validator, and tool executor.

mod anchor;
mod geojson;
mod models;
mod ngb;
mod tools;
mod tour;

pub use anchor::{
    anchor_all, anchor_item, extract_factual_badges, extract_runway_token, has_altitude_conflict,
    project_items,
};
pub use geojson::{airport_badges, airport_key, build_geojson, volume_for_item};
pub use models::{
    BriefingAirportBadge, BriefingAirportInfo, BriefingAltitudeDatum, BriefingAltitudeRange,
    BriefingAssistantFallbackReply, BriefingAttentionItem, BriefingCameraPreset, BriefingDigest,
    BriefingEffectiveTime, BriefingError, BriefingFilterGroup, BriefingFlightPhase,
    BriefingFlightRules, BriefingFlightTour, BriefingGeoLookup, BriefingGeometry,
    BriefingHazardCategory, BriefingItemFilter, BriefingKind, BriefingPassing,
    BriefingPlanPromptBundle, BriefingProjectedItem, BriefingRouteWaypoint,
    BriefingRunwayClosureLine, BriefingRunwaySegment, BriefingSeverity, BriefingShortKeyMapping,
    BriefingStopAnchor, BriefingToolRequest, BriefingToolResponse, BriefingTourProvenance,
    BriefingTourStop, EmptyGeoLookup, NgbParseContext, RawTourStopDraft,
};
pub use ngb::{
    is_procedure_notam, notam_id, notam_severity, parse_attention_items, parse_hundreds,
    same_airport, summarize_deterministic,
};
pub use tools::BriefingToolExecutor;
pub use tour::{build_deterministic_tour, build_prompt_bundle, validate_and_ground_tour};
