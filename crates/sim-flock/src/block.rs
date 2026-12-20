//! `sim_core::Block` adapter hosting [`FlockWorld`] on the integer master clock.

use glam::Vec3;
use sim_core::{Block, BlockError, TICKS_PER_SECOND, TickSpan};

use crate::metrics::FlockMetrics;
use crate::world::{FlockWorld, FlockWorldSnapshot};

/// Fixed native update rate for [`FlockBlock`] (60 Hz).
pub const FLOCK_STEP_HZ: u64 = 60;
const _: () = assert!(TICKS_PER_SECOND.is_multiple_of(FLOCK_STEP_HZ));
/// Native period derived from the integer master clock.
pub const FLOCK_DEFAULT_PERIOD: TickSpan = TickSpan::from_ticks(TICKS_PER_SECOND / FLOCK_STEP_HZ);

/// Input signals read by [`FlockBlock`] on each step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FlockBlockInput {
    /// When `true`, toggles the active predator before advancing the step.
    pub toggle_predator: bool,
}

/// Summary signals published by [`FlockBlock`] after each step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlockBlockOutput {
    /// Current flock centroid in local coordinates (m).
    pub centroid: Vec3,
    /// Current mean normalized flock heading.
    pub mean_heading: Vec3,
    /// Order parameters and state hash.
    pub metrics: FlockMetrics,
}

/// Serializable snapshot of a [`FlockBlock`].
#[derive(Debug, Clone)]
pub struct FlockBlockSnapshot {
    /// Complete inner world state.
    pub world: FlockWorldSnapshot,
    /// Block native period.
    pub period: TickSpan,
}

/// Deterministic [`sim_core::Block`] wrapper around [`FlockWorld`].
#[derive(Debug, Clone)]
pub struct FlockBlock {
    world: FlockWorld,
    period: TickSpan,
}

impl FlockBlock {
    /// Wraps `world` at the default 60 Hz master-clock rate.
    #[must_use]
    pub fn new(world: FlockWorld) -> Self {
        Self {
            world,
            period: FLOCK_DEFAULT_PERIOD,
        }
    }

    /// Borrow the underlying [`FlockWorld`].
    #[must_use]
    pub fn world(&self) -> &FlockWorld {
        &self.world
    }

    /// Mutably borrow the underlying [`FlockWorld`].
    pub fn world_mut(&mut self) -> &mut FlockWorld {
        &mut self.world
    }
}

impl Block for FlockBlock {
    type Input = FlockBlockInput;
    type Output = FlockBlockOutput;
    type Snapshot = FlockBlockSnapshot;

    fn period(&self) -> TickSpan {
        self.period
    }

    fn step(&mut self, input: &Self::Input) -> Result<(), BlockError> {
        if input.toggle_predator {
            self.world.toggle_predator();
        }
        let dt_s = self.period.as_seconds() as f32;
        if !dt_s.is_finite() || dt_s <= 0.0 {
            return Err(BlockError::InputOutOfRange {
                block: "sim_flock",
                input: "period",
                detail: format!("non-positive period {dt_s}"),
            });
        }
        self.world.step(dt_s);
        let centroid = self.world.centroid();
        if !centroid.is_finite() {
            return Err(BlockError::NonFiniteState {
                block: "sim_flock",
                detail: "flock centroid became non-finite".to_owned(),
            });
        }
        Ok(())
    }

    fn output(&self) -> Self::Output {
        FlockBlockOutput {
            centroid: self.world.centroid(),
            mean_heading: self.world.mean_heading(),
            metrics: self.world.compute_metrics(),
        }
    }

    fn snapshot(&self) -> Self::Snapshot {
        FlockBlockSnapshot {
            world: self.world.snapshot(),
            period: self.period,
        }
    }

    fn restore(&mut self, snapshot: &Self::Snapshot) {
        self.world.restore(&snapshot.world);
        self.period = snapshot.period;
    }
}
