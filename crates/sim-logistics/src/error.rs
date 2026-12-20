//! Typed error conditions returned by `sim-logistics`.

use thiserror::Error;

/// Errors returned while configuring or stepping a [`crate::LogisticsState`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LogisticsError {
    /// Invalid resource, duration, or thermal parameter.
    #[error("invalid logistics parameter `{parameter}`: {detail}")]
    InvalidParameter {
        /// Parameter name.
        parameter: &'static str,
        /// Validation failure explanation.
        detail: String,
    },
    /// Referenced entity identifier is not registered in the logistics state.
    #[error("entity `{0}` not registered")]
    UnknownEntity(String),
    /// Duplicate entity registration attempted.
    #[error("entity `{0}` already registered")]
    EntityAlreadyRegistered(String),
}
