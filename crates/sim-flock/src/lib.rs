//! Deterministic, data-oriented bird flocking, fish schooling, and collective swarm C2
//! simulation engine.
//!
//! Provides seven biologically grounded presets plus multi-cohort collective C2 (`TransferFraction`,
//! automatic `BatteryRotationPolicy` RTB + reserve backfill, `SpatialField` sculpting, multi-faction
//! `ExternalActor`s, `TurnWaveImpulse`s, and honest partial-information `FactionObservationSnapshot`s)
//! on a zero-allocation-per-step SoA spatial hash grid that compiles cleanly on both native and
//! `wasm32-unknown-unknown`.

mod block;
mod c2;
mod dynamics;
mod grid;
mod metrics;
mod predator;
mod preset;
mod soa;
mod world;

#[cfg(test)]
mod tests;

pub use block::{
    FLOCK_DEFAULT_PERIOD, FLOCK_STEP_HZ, FlockBlock, FlockBlockInput, FlockBlockOutput,
    FlockBlockSnapshot,
};
pub use c2::{
    ActorRole, BatteryRotationPolicy, C2Engine, C2Event, CohortConfig, CohortRole, CohortTelemetry,
    DrillKind, ExternalActor, ExternalActorView, Faction, FactionObservationSnapshot, Perspective,
    PhaseRegime, SensedContactLobe, SpatialField, SpatialFieldKind, SwarmControlCommand,
    TransferCriteria, TransferFraction, TurnWaveImpulse,
};
pub use grid::SpatialGrid;
pub use metrics::{BenchmarkSample, FlockMetrics, run_scaling_benchmark};
pub use predator::{PREDATOR_TRAIL_CAPACITY, PredatorState, PredatorTrailPoint};
pub use preset::{
    DEFAULT_AGENT_COUNT, DomainKind, FlockParams, FlockPreset, InteractionMode, PredatorMode,
};
pub use soa::AgentBuffers;
pub use world::{FlockError, FlockWorld, FlockWorldSnapshot, GeodeticPlacement, MAX_AGENT_COUNT};
