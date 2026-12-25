//! The test card a package declares under [`CALIBRATION_SUITE_ASSET`]: what an
//! aircraft is to do, as its handbook and flight tests state it.

mod climb_time;
pub(crate) mod jet_schema;
pub(crate) mod schema;

pub use climb_time::{BrakeReleaseStart, ClimbTimeBenchmark};
pub use jet_schema::{
    DescentBenchmark, LandingBenchmark, MissionProfileSpec, MissionSegmentKind, MissionSegmentSpec,
    StaticThrustBenchmark,
};
pub use schema::{
    CalibrationSuite, CalibrationTolerances, ClimbBenchmark, CruiseBenchmark,
    EmpiricalFlightSegment, EmpiricalSegmentMode, HandbookProperty, StallBenchmark,
    StaticRunupBenchmark, TailProfile, TakeoffBenchmark,
};

/// Canonical asset path inside a fixed-wing system package declaring its
/// POH and empirical flight-test calibration suite.
pub const CALIBRATION_SUITE_ASSET: &str = "performance/poh_benchmarks.json";
