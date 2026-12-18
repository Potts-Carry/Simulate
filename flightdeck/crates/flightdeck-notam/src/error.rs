//! Typed error definitions for [`crate::NotamCoordinator`].

use flightdeck_map::airspace::tfr::TfrError;
use flightdeck_store::StoreError;
use thiserror::Error;

/// Errors returned while ingesting notices, planning syncs, or reading/writing cache.
#[derive(Debug, Error)]
pub enum NotamError {
    /// Persistent [`flightdeck_store::CacheStore`] failure.
    #[error("cache store error: {0}")]
    Store(#[from] StoreError),
    /// FAA Graphic TFR index parse or validation failure.
    #[error("graphic TFR error: {0}")]
    Tfr(#[from] TfrError),
    /// Malformed JSON payload from NMS, host, or briefing inputs.
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
    /// Caller-supplied argument violated bounds or invariants.
    #[error("invalid notice input: {0}")]
    InvalidInput(String),
}
