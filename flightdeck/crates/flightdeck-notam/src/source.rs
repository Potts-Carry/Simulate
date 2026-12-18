//! Source identifiers, field-level authority ranking, and freshness/retention policies.

use serde::{Deserialize, Serialize};

/// FAA XNOTAM Graphic TFR feed (`tfr.faa.gov`).
pub const FAA_GRAPHIC_TFR: &str = "faa_graphic_tfr";
/// FAA NOTAM Management Service relayed by `sokoly-cloud`.
pub const FAA_NMS: &str = "faa_nms";
/// Leidos NGBV2 preflight briefing response.
pub const LEIDOS_NGB: &str = "leidos_ngb";
/// Reserved European Aeronautical Database feed.
pub const EUROCONTROL_EAD: &str = "eurocontrol_ead";
/// Reserved NAV CANADA NOTAM feed.
pub const NAVCANADA: &str = "navcanada";
/// Reserved global ICAO NOTAM feed.
pub const ICAO_GLOBAL: &str = "icao_global";
/// Reserved FIS-B UAT cockpit uplink feed.
pub const FISB: &str = "fisb";

/// Graphic TFR freshness threshold in seconds (`30 min`).
pub const GRAPHIC_TFR_STALE_S: i64 = 1_800;
/// NMS layer/query freshness threshold in seconds (`15 min`).
pub const NMS_STALE_S: i64 = 900;
/// Unconfirmed NOTAM contributions older than `24 h` are evicted to avoid stale ghosts.
pub const HARD_EVICT_STALE_S: i64 = 86_400;
/// Withdrawal tombstones live `24 h` to block resurrection from stale caches or old briefings.
pub const TOMBSTONE_TTL_S: i64 = 86_400;
/// Expired items stay visible briefly (`1 h`) for audit before eviction unless exempt.
pub const EXPIRED_GRACE_S: i64 = 3_600;
/// Soft cap on total resident NOTAM contributions before LRU eviction (TFRs/route/viewport exempt).
pub const MAX_CACHED_CONTRIBUTIONS: usize = 2_000;
/// Maximum number of retained official Leidos briefing digests.
pub const BRIEFING_RETENTION_LIMIT: usize = 3;
/// Briefing archive retention horizon in seconds (`24 h`).
pub const BRIEFING_TTL_S: i64 = 86_400;

/// Deterministic multi-source field priority rules.
pub struct SourcePriority;

impl SourcePriority {
    /// Higher score wins for text, schedule, severity, and cancellation authority.
    #[must_use]
    pub fn text_rank(source_id: &str) -> u8 {
        match source_id {
            FAA_NMS | EUROCONTROL_EAD | NAVCANADA | ICAO_GLOBAL => 100,
            FAA_GRAPHIC_TFR => 80,
            LEIDOS_NGB => 60,
            FISB => 40,
            _ => 20,
        }
    }

    /// Higher score wins for 2D/3D polygon geometry.
    #[must_use]
    pub fn geometry_rank(source_id: &str) -> u8 {
        match source_id {
            FAA_GRAPHIC_TFR => 100,
            FAA_NMS | EUROCONTROL_EAD | NAVCANADA | ICAO_GLOBAL => 80,
            LEIDOS_NGB => 60,
            FISB => 40,
            _ => 20,
        }
    }
}

/// Per-source sync telemetry persisted in `meta` (`CacheStore`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceHealth {
    /// Canonical source ID (`faa_graphic_tfr`, `faa_nms`, ...).
    pub source_id: String,
    /// Last successful confirmation time (UTC Unix seconds).
    pub last_sync_utc_s: Option<i64>,
    /// Server high-water cursor RFC-3339 timestamp for delta `?since=...`.
    pub cursor_utc: Option<String>,
    /// Last weak `ETag` received for the global layers feed.
    pub etag: Option<String>,
    /// Most recent upstream error reason, cleared on 200/304 success.
    pub last_error: Option<String>,
    /// `"ok"`, `"unauthenticated"`, `"http_503"`, `"offline"`, etc.
    pub upstream_status: String,
    /// `"complete"`, `"partial"`, or `"empty"`.
    pub coverage: String,
    /// Earliest UTC Unix second allowed before retrying after `429` / `503`.
    pub backoff_until_utc_s: Option<i64>,
    /// Consecutive error streak for exponential backoff.
    pub consecutive_errors: u32,
}

impl SourceHealth {
    /// Creates an empty initial health record for `source_id`.
    #[must_use]
    pub fn new(source_id: impl Into<String>) -> Self {
        Self {
            source_id: source_id.into(),
            last_sync_utc_s: None,
            cursor_utc: None,
            etag: None,
            last_error: None,
            upstream_status: "pending".to_owned(),
            coverage: "empty".to_owned(),
            backoff_until_utc_s: None,
            consecutive_errors: 0,
        }
    }

    /// Returns `true` if the source has not succeeded, had an error, or exceeded `stale_after_s`.
    #[must_use]
    pub fn is_stale(&self, now_utc_s: i64, stale_after_s: i64) -> bool {
        let Some(last_sync) = self.last_sync_utc_s else {
            return true;
        };
        if self.last_error.is_some() {
            return true;
        }
        now_utc_s.saturating_sub(last_sync) > stale_after_s
    }

    /// Records a successful sync at `now_utc_s`.
    pub fn record_success(
        &mut self,
        now_utc_s: i64,
        cursor_utc: Option<String>,
        etag: Option<String>,
        coverage: &str,
        upstream_status: &str,
    ) {
        self.last_sync_utc_s = Some(now_utc_s);
        if let Some(c) = cursor_utc {
            self.cursor_utc = Some(c);
        }
        if let Some(tag) = etag {
            self.etag = Some(tag);
        }
        self.last_error = None;
        self.upstream_status = upstream_status.to_owned();
        self.coverage = coverage.to_owned();
        self.backoff_until_utc_s = None;
        self.consecutive_errors = 0;
    }

    /// Records a failed or throttled sync without wiping cached items.
    pub fn record_failure(
        &mut self,
        now_utc_s: i64,
        status_label: &str,
        retry_after_s: Option<i64>,
    ) {
        self.last_error = Some(status_label.to_owned());
        self.upstream_status = status_label.to_owned();
        self.consecutive_errors = self.consecutive_errors.wrapping_add(1).min(8);
        let exp_backoff = 30_i64.saturating_mul(1_i64 << self.consecutive_errors.min(5));
        let wait = retry_after_s.unwrap_or(exp_backoff).clamp(5, 1_800);
        self.backoff_until_utc_s = Some(now_utc_s.saturating_add(wait));
    }
}
