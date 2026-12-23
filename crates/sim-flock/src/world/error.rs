//! Why a flock world refuses to be built or a command refuses to run.

use thiserror::Error;

/// Most agents one world may hold, about three times the largest benchmarked flock.
pub const MAX_AGENT_COUNT: usize = 100_000;

/// Refuses an empty flock and one too large to allocate and step safely.
pub(super) fn check_agent_count(count: usize) -> Result<(), FlockError> {
    match count {
        0 => Err(FlockError::EmptyFlock),
        1..=MAX_AGENT_COUNT => Ok(()),
        requested => Err(FlockError::TooManyAgents { requested }),
    }
}

/// Errors returned when constructing or advancing a [`FlockWorld`](crate::FlockWorld).
#[derive(Debug, Error, Clone, PartialEq)]
pub enum FlockError {
    /// Requested agent count is zero.
    #[error("agent count must be at least 1")]
    EmptyFlock,
    /// Step delta time was non-finite or non-positive.
    #[error("invalid timestep dt_s={0}; expected finite value > 0")]
    InvalidTimestep(f32),
    /// Unknown drill identifier passed to `LoadDrill`.
    #[error("unknown drill identifier `{0}`")]
    UnknownDrill(String),
    /// More agents were requested than one world may hold.
    #[error("agent count {requested} is above the limit of {MAX_AGENT_COUNT}")]
    TooManyAgents {
        /// Agent count asked for.
        requested: usize,
    },
    /// A command named a cohort the engine does not have.
    #[error("unknown cohort {0}")]
    UnknownCohort(u8),
    /// A command held an infinite or undefined number.
    #[error("{0} must be a finite number")]
    NotFinite(&'static str),
    /// The engine already holds as many of these as it can.
    #[error("no room for more {what}; the limit is {limit}")]
    LimitReached {
        /// What ran out of room.
        what: &'static str,
        /// The most the engine holds.
        limit: usize,
    },
    /// A manual rotation was asked for before a battery rotation policy was set.
    #[error("no battery rotation policy is set")]
    NoRotationPolicy,
    /// A key clip was requested from the physics world, which cannot render.
    #[error("key clips are rendered by the host application, not by the flock world")]
    NeedsRenderer,
}
