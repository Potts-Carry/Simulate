//! Sans-IO engagement effects, intercept kinematics, and OMS battle damage assessment.
//!
//! Evaluates deterministic guidance/intercept kinematics, jamming-aware probability of
//! kill ([`PkModel`]), functional subsystem and service damage state transitions backed
//! by [`sim_oms::SubsystemStateMachine`] and [`sim_oms::ServiceStateMachine`], and
//! provenance-tagged [`BdaReport`] records with zero OS entropy.

mod damage;
mod engine;
mod error;
mod kinematics;
mod rng;
#[cfg(test)]
mod tests;
mod types;

pub use damage::{
    PlatformDamageRecord, ServiceDamageState, ServiceDamageTransition, SubsystemDamageState,
    SubsystemDamageTransition,
};
pub use engine::{EffectsEngine, EffectsSnapshot};
pub use error::EffectsError;
pub use kinematics::{InterceptKinematics, compute_intercept_kinematics};
pub use rng::EffectsRng;
pub use types::{
    BdaReport, EngagementRequest, EvidenceTag, GuidanceMode, InterceptOutcome, PkModel,
};
