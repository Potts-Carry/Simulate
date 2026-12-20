//! Deterministic, data-oriented bird flocking and fish schooling simulation.
//!
//! Provides seven biologically grounded presets (starling murmuration ribbons,
//! Cavagna inertial-spin turn waves, peregrine falcon split, Couzin milling
//! torus, predator fountain vacuole, dipolar burst-and-coast parallel stream,
//! and classic Reynolds Boids baseline) on a zero-allocation-per-step SoA
//! spatial hash grid with parallel `std::thread::scope` updates.

mod block;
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
pub use grid::SpatialGrid;
pub use metrics::{BenchmarkSample, FlockMetrics, run_scaling_benchmark};
pub use predator::{PREDATOR_TRAIL_CAPACITY, PredatorState, PredatorTrailPoint};
pub use preset::{
    DEFAULT_AGENT_COUNT, DomainKind, FlockParams, FlockPreset, InteractionMode, PredatorMode,
};
pub use soa::AgentBuffers;
pub use world::{FlockError, FlockWorld, FlockWorldSnapshot, GeodeticPlacement};
