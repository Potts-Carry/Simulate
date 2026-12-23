//! A scanning weather radar that sees only what its antenna receives.
//!
//! [`WeatherRadar`] turns its antenna on the master clock and paints one
//! radial at a time. Each radial marches outward through the simulated world:
//! rain from an [`sim_atmosphere::AtmosphereField`] averaged over the beam's
//! height, two-way loss through the rain in front, sea and land echoes from a
//! [`sim_rf::RadarSurface`], and receiver noise. The beam bends over a 4/3-radius
//! Earth, so the horizon and high ground hide what lies behind them.
//!
//! Consumers read [`Radial`]s or the picture of a [`PpiScreen`]. Neither
//! carries the true rain field, only the reflectivity the receiver infers.
//!
//! Noise is a hash of the seed, the radial and the range gate, so a run
//! repeats exactly and does not depend on how the host slices time. A clone of
//! a [`WeatherRadar`] is its snapshot.

mod beam;
mod error;
#[cfg(test)]
mod fixtures;
mod ppi;
mod scan;
mod spec;
mod trace;

pub use error::RadarError;
pub use ppi::{PpiScreen, PpiStyle, ScopeUp};
pub use scan::{METERS_PER_NAUTICAL_MILE, RadarControls, RadarPlatform, Radial, WeatherRadar};
pub use spec::RadarSpec;
