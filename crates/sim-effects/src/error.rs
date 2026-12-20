//! Typed error conditions returned by `sim-effects`.

use sim_oms::OmsError;
use thiserror::Error;

/// Errors returned while configuring platforms or evaluating engagements.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EffectsError {
    /// Invalid engagement, range, or Pk parameter.
    #[error("invalid effects parameter `{parameter}`: {detail}")]
    InvalidParameter {
        /// Parameter name.
        parameter: &'static str,
        /// Validation failure explanation.
        detail: String,
    },
    /// Rejected OMS service or subsystem lifecycle transition.
    #[error(transparent)]
    Oms(#[from] OmsError),
    /// Referenced target platform is not registered in the damage registry.
    #[error("target platform `{0}` not registered")]
    UnknownPlatform(String),
    /// Referenced subsystem is not registered on the target platform.
    #[error("subsystem `{subsystem_id}` not registered on platform `{platform_id}`")]
    UnknownSubsystem {
        /// Owning platform identifier.
        platform_id: String,
        /// Missing subsystem identifier.
        subsystem_id: String,
    },
}
