//! Typed errors for the thin `flightdeck-pilotage` GCS adapter.

use thiserror::Error;

/// Errors raised when registering endpoints, switching monitored vehicles, or fencing leases.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PilotageAdapterError {
    /// Requested endpoint identifier is empty or missing a URI.
    #[error("invalid vehicle endpoint `{id}`: {reason}")]
    InvalidEndpoint {
        /// Endpoint identifier.
        id: String,
        /// Validation failure explanation.
        reason: &'static str,
    },
    /// Referenced endpoint ID is not registered with [`crate::EfbGcsMonitor`].
    #[error("unknown vehicle endpoint `{0}`")]
    UnknownEndpoint(String),
    /// A second takeover was requested while another vehicle/scope lease is still active or pending.
    #[error("cannot take control of `{requested}` while `{held}` is active; release first")]
    ReleaseBeforeTakeRequired {
        /// Currently held or pending endpoint ID.
        held: String,
        /// Newly requested endpoint ID.
        requested: String,
    },
    /// Release or generation update targeted an endpoint that does not hold the active slot.
    #[error("no matching active lease for endpoint `{0}`")]
    NoActiveLease(String),
    /// A lease grant arrived with a stale or regressed fencing generation.
    #[error("stale generation {received} for endpoint `{endpoint_id}` (current {current})")]
    StaleGeneration {
        /// Endpoint identifier.
        endpoint_id: String,
        /// Previously accepted fencing generation.
        current: u64,
        /// Incoming regressed generation.
        received: u64,
    },
}
