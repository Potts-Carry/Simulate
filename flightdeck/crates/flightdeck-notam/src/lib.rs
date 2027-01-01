//! Unified EFB NOTAM, FAA Graphic TFR, and Leidos NGB briefing coordinator.
//!
//! Pure synchronous state machine and projection engine with zero network I/O
//! and injected UTC timestamps (`now_utc_s: i64`), backed incrementally by
//! [`flightdeck_store::CacheStore`].

mod coordinator;
pub mod env_gate;
mod error;
mod key;
mod model;
mod planner;
mod project;
mod source;
mod textgeo;
mod wire;

pub use coordinator::{NotamCoordinator, NoticeFlight, RouteRestrictions};
pub use env_gate::{
    BuildEnv, EndpointPolicyError, active_build_env, is_staging_build, is_test_or_regression_notam,
    validate_endpoint_url_for_env, validate_rp_id_for_env,
};
pub use error::NotamError;
pub use key::{
    CanonicalKey, facilities_match, normalize_condition_text, normalize_facility_code,
    parse_canonical_key,
};
pub use model::{
    BriefingArchiveEntry, BriefingItemBadgeEntry, BriefingItemStatusBadge, ClientTombstone,
    FacilityNotamEntry, FacilityNotamSummary, FusedNotam, NotamStatusSummary, NoticeDeltaSummary,
    PruneReport,
};
pub use planner::{ScopeSyncState, SyncAction, SyncContext, SyncPlanner};
pub use source::{
    BRIEFING_RETENTION_LIMIT, BRIEFING_TTL_S, EUROCONTROL_EAD, EXPIRED_GRACE_S, FAA_GRAPHIC_TFR,
    FAA_NMS, FISB, GRAPHIC_TFR_STALE_S, HARD_EVICT_STALE_S, ICAO_GLOBAL, LEIDOS_NGB,
    MAX_CACHED_CONTRIBUTIONS, NAVCANADA, NMS_STALE_S, SourceHealth, SourcePriority,
    TOMBSTONE_TTL_S,
};
pub use wire::{
    NmsAltitudeDatum, NmsClassification, NmsEnvelope, NmsGeometry, NmsKeyword, NmsLatLon,
    NmsNotamItem, NmsSeverity, NmsTombstone, format_unix_rfc3339, parse_rfc3339_unix_s,
};
