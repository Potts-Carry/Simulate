//! Typed error conditions returned by `sim-emso`.

use sim_oms::OmsError;
use thiserror::Error;

/// Errors returned while configuring or stepping an [`crate::EmsoWorld`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EmsoError {
    /// Invalid physical or configuration parameter.
    #[error("invalid EMSO parameter `{parameter}`: {detail}")]
    InvalidParameter {
        /// Parameter name.
        parameter: &'static str,
        /// Validation failure explanation.
        detail: String,
    },
    /// OMS SAIF aperture arbitration or RF link emulation failure.
    #[error(transparent)]
    Oms(#[from] OmsError),
    /// Underlying `world-propagation` model failure.
    #[error("propagation model error: {0}")]
    Propagation(String),
    /// Referenced emitter identifier was not registered in the world.
    #[error("emitter `{0}` not registered")]
    EmitterNotFound(String),
    /// Referenced receiver identifier was not registered in the world.
    #[error("receiver `{0}` not registered")]
    ReceiverNotFound(String),
}
