//! Collective command-and-control (C2), resource rotation, spatial fields, external actors,
//! and honest partial-information observation for [`crate::FlockWorld`].

pub mod drills;
pub mod engine;
pub mod forces;
pub mod observe;
pub mod tracks;
pub mod types;
pub mod validate;
pub mod wire;

#[cfg(test)]
mod tests;

pub use engine::C2Engine;
pub use types::{
    ActorRole, BatteryRotationPolicy, C2Event, CohortConfig, CohortRole, DrillKind, ExternalActor,
    ExternalActorView, Faction, Perspective, PhaseRegime, SpatialField, SpatialFieldKind,
    TransferCriteria, TransferFraction, TurnWaveImpulse,
};
pub use wire::{
    CohortTelemetry, FactionObservationSnapshot, SensedContactLobe, SwarmControlCommand,
};
