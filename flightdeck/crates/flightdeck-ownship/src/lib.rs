//! What every flight deck crate shares: the planet under the aircraft, the state of the own
//! ship over it, and one error type. It knows no radio link, chart or screen.

pub mod altimetry;
pub mod error;
pub mod flight_phase;
pub mod guidance;
pub mod planet;
pub mod telemetry;

pub use error::FlightDeckError;
pub use planet::{PlanetaryBodyId, PlanetaryReference};
pub use telemetry::{
    ActiveRoute, FEET_TO_METRES, FPM_TO_MPS, KNOTS_TO_MPS, OwnshipIdentity, OwnshipState,
    RouteWaypoint, TelemetryClock, TelemetryGroup,
};
