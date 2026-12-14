//! Offline multi-aircraft experiments. Each [AirspaceEnv] shares pads among
//! aircraft. Each job in [run_batch] owns an independent world.
//!
//! ```
//! use sim_airspace::{AirspaceEnv, Scenario, DeferDeparture, seconds};
//! # fn main() -> Result<(), sim_airspace::Error> {
//! let mut parent = AirspaceEnv::new(Scenario::two_flights()?)?;
//! let initial = parent.reset(42)?;
//! let before_dispatch = parent.snapshot()?;
//! let mut child = AirspaceEnv::fork(&before_dispatch)?;
//! child.step(&[DeferDeparture::new("hold", initial.at, "A", seconds(120))])?;
//! assert_eq!(parent.observe(), initial);
//! # Ok(()) }
//! ```

mod contract;
mod rollout;
mod scenario;
mod world;

pub use contract::{
    AIRSPACE_SCHEMA_VERSION, AircraftTruth, Booking, Candidate, DeferDeparture, Entry,
    EpisodeTruth, Error, Event, EventKind, Execution, FlightView, Missing, Model, Motion,
    ObservationFrame, PadClosure, Phase, Slot, Source, Stage, Step, StopReason, TruthFrame,
};
pub use rollout::{BatchJob, BatchResults, Fcfs, Policy, Sink, Transition, run_batch};
pub use scenario::{Cruise, Flight, Point, Scenario, Stick, Vertiport};
pub use sim_spacetime::{SimInstant, TICKS_PER_SECOND, TickSpan};
pub use world::{
    AirspaceEnv, ForkPoint, LegCounts, LegResult, Manifest, Metrics, Report, RolloutDataset,
    Snapshot, Target, Window, WindowConfig,
};

/// Master-clock instant a whole number of seconds from scenario start.
#[must_use]
pub const fn seconds(value: u64) -> SimInstant {
    SimInstant::START.advanced(TickSpan::from_seconds_and_subsec_ticks(value, 0))
}

fn span(seconds: u32) -> TickSpan {
    TickSpan::from_seconds_and_subsec_ticks(seconds.into(), 0)
}

fn milliseconds(ms: u32) -> TickSpan {
    TickSpan::from_ticks_u128(TickSpan::MILLISECOND.ticks_u128() * u128::from(ms))
}
