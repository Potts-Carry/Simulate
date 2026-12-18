//! Domain models for fused NOTAMs, tombstones, briefing archives, facility views, and telemetry.

use crate::key::CanonicalKey;
use crate::source::SourceHealth;
use crate::wire::{
    NmsAltitudeDatum, NmsClassification, NmsGeometry, NmsKeyword, NmsNotamItem, NmsSeverity,
};
use flightdeck_briefing::{
    BriefingAttentionItem, BriefingDigest, BriefingPassing, BriefingSeverity,
};
use serde::{Deserialize, Serialize};

/// Active withdrawal tombstone preventing resurrection of a cancelled NOTAM.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientTombstone {
    /// Wire canonical key (`"fdc:6/3491"`, `"dom:EWR:12/045"`).
    pub canonical_key: String,
    /// Human-readable NOTAM identifier.
    pub notam_id: String,
    /// Authoritative source that issued the cancellation (`faa_nms`, ...).
    pub source_id: String,
    /// UTC Unix seconds when the cancellation/replacement took effect.
    pub withdrawn_utc_s: i64,
    /// `"cancelled"` or `"replaced_by:<id>"`.
    pub reason: String,
}

/// Fused cross-source NOTAM entry synthesized from live contributions and official briefings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FusedNotam {
    /// Canonical key shared across sources.
    pub canonical_key: CanonicalKey,
    /// Wire key string (`"fdc:6/3491"`, ...).
    pub wire_key: String,
    /// Display identifier from the highest-authority text source.
    pub notam_id: String,
    /// All contributing source identifiers (`["faa_graphic_tfr", "faa_nms"]`).
    pub sources: Vec<String>,
    /// Issuing accountability facility.
    pub accountability: String,
    /// Affected facility code (`EWR`, `KEWR`, `KJFK`).
    pub location: String,
    /// Optional ICAO location indicator.
    pub icao_location: Option<String>,
    /// Charted SUA `AirspaceKey` if applicable.
    pub affected_airspace_key: Option<String>,
    /// Classification.
    pub classification: NmsClassification,
    /// Subject keyword.
    pub keyword: NmsKeyword,
    /// Operational severity (incorporating Leidos §5.7 boost when present).
    pub severity: NmsSeverity,
    /// Effective start in UTC Unix seconds.
    pub effective_start_utc_s: i64,
    /// Effective end in UTC Unix seconds (`None` = UFN/PERM).
    pub effective_end_utc_s: Option<i64>,
    /// Schedule text.
    pub schedule_text: String,
    /// Condition body text.
    pub text: String,
    /// Full issued NOTAM text.
    pub raw_text: String,
    /// Plain-language decode.
    pub plain_text: String,
    /// Lower limit in feet.
    pub lower_ft: Option<i32>,
    /// Lower datum.
    pub lower_altitude_datum: Option<NmsAltitudeDatum>,
    /// Upper limit in feet.
    pub upper_ft: Option<i32>,
    /// Upper datum.
    pub altitude_datum: Option<NmsAltitudeDatum>,
    /// Best-available lateral geometry (Graphic TFR preferred, else NMS).
    pub geometry: Option<NmsGeometry>,
    /// Raw `world_notice` JSON mirror from NMS.
    pub world_notice: Option<serde_json::Value>,
    /// Last updated timestamp (UTC Unix seconds).
    pub last_updated_utc_s: i64,
    /// Last confirmation/fetch timestamp (UTC Unix seconds) used for 24h stale eviction.
    pub confirmed_utc_s: i64,
    /// Whether this canonical FDC is backed by FAA Graphic TFR XNOTAM geometry.
    pub has_graphic_tfr: bool,
    /// Route crossing timing/coordinates if enriched by a retained Leidos briefing.
    pub briefing_passing: Option<BriefingPassing>,
    /// Primary authority item preserved for inspection.
    pub primary_item: NmsNotamItem,
}

/// Persisted official Leidos NGB briefing metadata and parsed items (PDF stays on disk in Tier 3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BriefingArchiveEntry {
    /// Briefing UUID/transaction ID.
    pub briefing_id: String,
    /// Route fingerprint (`KEWR->KBOS@VFR...`) to detect stale briefing mismatches.
    pub route_fingerprint: String,
    /// Relative or sandbox PDF file path (`Caches/briefings/<id>.pdf`).
    pub pdf_path: Option<String>,
    /// UTC Unix seconds when the briefing was retrieved.
    pub fetched_utc_s: i64,
    /// Parsed `BriefingAttentionItem`s from the NGB briefing.
    pub items: Vec<BriefingAttentionItem>,
    /// Optional deterministic digest.
    pub digest: Option<BriefingDigest>,
}

/// Live comparison status of a historical Leidos briefing item against NMS & UTC time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BriefingItemStatusBadge {
    /// Still active / uncontradicted by live NMS.
    Active,
    /// NMS carries a newer revision or updated text for this canonical NOTAM.
    UpdatedByNms,
    /// NMS cancelled or issued a tombstone for this NOTAM.
    CancelledByNms,
    /// Briefing effective end time has elapsed at `now_utc_s`.
    Expired,
}

/// Per-item live status badge attached to retained Leidos briefings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BriefingItemBadgeEntry {
    /// Original briefing `BriefingAttentionItem.id`.
    pub item_id: String,
    /// Normalized canonical wire key (`"fdc:6/3491"`, `"dom:EWR:12/045"`).
    pub canonical_key: String,
    /// Comparison outcome.
    pub status: BriefingItemStatusBadge,
    /// Short explanation (`"Replaced by FDC 6/3495"`, `"Updated 14:20Z"`, `"Expired"`).
    pub detail: String,
}

/// Live airport NOTAM entry formatted for airport details sheets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FacilityNotamEntry {
    /// Canonical wire key.
    pub canonical_key: String,
    /// Display identifier (`!EWR 12/045`, `A5543/26 KBDL`).
    pub notam_id: String,
    /// Subject keyword (`RWY`, `TWY`, `IAP`, `AD`, ...).
    pub keyword: NmsKeyword,
    /// Operational severity.
    pub severity: NmsSeverity,
    /// Effective window summary.
    pub effective_start_utc_s: i64,
    /// Optional end timestamp.
    pub effective_end_utc_s: Option<i64>,
    /// True for active runway/taxiway/aerodrome closures.
    pub is_closure: bool,
    /// Condition text.
    pub text: String,
    /// Full raw NOTAM string.
    pub raw_text: String,
    /// Plain text decode when available.
    pub plain_text: String,
    /// Contributing sources.
    pub sources: Vec<String>,
}

/// Airport-scoped live NOTAM summary with honest freshness indicators.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FacilityNotamSummary {
    /// Requested airport/facility code.
    pub facility: String,
    /// True when NMS data for this airport is stale or errored.
    pub stale: bool,
    /// UTC Unix seconds when NMS was last confirmed (`None` if never synced).
    pub as_of_utc_s: Option<i64>,
    /// Upstream status string (`"ok"`, `"unauthenticated"`, `"http_503"`, ...).
    pub upstream_status: String,
    /// Deduplicated active NOTAM entries ordered by severity descending.
    pub items: Vec<FacilityNotamEntry>,
}

/// Summary of an ingestion or time-advance operation for host UI scheduling.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeDeltaSummary {
    /// Items added or updated in this call.
    pub ingested: usize,
    /// Items retired via `cancelled` or server tombstones.
    pub retired: usize,
    /// Incoming items ignored because an active tombstone forbids resurrection.
    pub ignored_tombstoned: usize,
    /// Items or tombstones evicted during maintenance pruning.
    pub pruned: usize,
    /// Next UTC Unix timestamp when a scheduled TFR/NOTAM activates or expires.
    pub next_change_utc_s: Option<i64>,
    /// Old briefing PDF paths displaced by retention limit or 24h TTL for disk GC.
    pub removed_pdf_paths: Vec<String>,
}

/// Summary of [`crate::NotamCoordinator::prune`] eviction counts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PruneReport {
    /// Expired NOTAM contributions evicted past 1h grace.
    pub expired_removed: usize,
    /// Unconfirmed contributions evicted past 24h hard TTL.
    pub stale_removed: usize,
    /// Least-recently-updated excess contributions evicted over cap.
    pub lru_removed: usize,
    /// Expired tombstones evicted past 24h retention.
    pub tombstones_removed: usize,
    /// Old briefing archive records removed beyond 3/24h.
    pub briefings_removed: usize,
    /// Tier-3 PDF file paths to unlink on disk.
    pub removed_pdf_paths: Vec<String>,
}

/// High-level coordinator health and status exposed to Swift / UI layer controls.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotamStatusSummary {
    /// Active/upcoming Graphic TFR notice count.
    pub tfr_count: usize,
    /// Pending Graphic TFR XML detail downloads.
    pub pending_tfr_details: usize,
    /// Fused live NOTAM count (after dedup/tombstone filtering).
    pub fused_count: usize,
    /// Active anti-resurrection tombstone count.
    pub tombstone_count: usize,
    /// Retained official briefing count.
    pub briefing_count: usize,
    /// Whether Graphic TFR feed is stale.
    pub tfr_stale: bool,
    /// Whether NMS feed is stale.
    pub nms_stale: bool,
    /// Last confirmed UTC timestamp for Graphic TFR.
    pub tfr_as_of_utc_s: Option<i64>,
    /// Last confirmed UTC timestamp for NMS.
    pub nms_as_of_utc_s: Option<i64>,
    /// High-water server cursor RFC-3339 timestamp for NMS incremental `?since=`.
    pub nms_cursor_utc: Option<String>,
    /// Upstream status string for Graphic TFR.
    pub tfr_upstream_status: String,
    /// Upstream status string for NMS.
    pub nms_upstream_status: String,
    /// Earliest upcoming schedule transition UTC Unix timestamp.
    pub next_change_utc_s: Option<i64>,
    /// Detailed per-source health telemetry.
    pub sources: Vec<SourceHealth>,
}

pub(crate) fn merge_briefing_severity(nms: NmsSeverity, brief: BriefingSeverity) -> NmsSeverity {
    let mapped = match brief {
        BriefingSeverity::Warning => NmsSeverity::Warning,
        BriefingSeverity::Caution => NmsSeverity::Caution,
        BriefingSeverity::Advisory => NmsSeverity::Advisory,
        BriefingSeverity::Info => NmsSeverity::Info,
    };
    if mapped > nms { mapped } else { nms }
}
