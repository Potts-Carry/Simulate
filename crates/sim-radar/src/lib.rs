//! Airborne weather radars that see only what their antennas receive.
//!
//! [`WeatherRadar`] turns its antenna on the master clock and paints one
//! radial at a time. Each radial marches outward through the simulated world:
//! rain from an [`sim_atmosphere::AtmosphereField`] averaged over the beam's
//! height, two-way loss through the rain in front, sea and land echoes from a
//! [`sim_rf::RadarSurface`], and receiver noise. The beam bends over a 4/3-radius
//! Earth, so the horizon and high ground hide what lies behind them.
//!
//! [`TailRadar`] turns about the fuselage with a beam that looks forward of
//! abeam on one sweep and aft on the next. It reads the speed of the rain as
//! well as its strength, wrapped as its pulse rate wraps it, and works out the
//! wind where both beams have seen the same air.
//!
//! Consumers read [`Radial`]s, [`TailRay`]s and [`WindSheet`]s or the picture
//! of a [`PpiScreen`] or a [`TailScreen`]. None carries the true weather, only what the receiver
//! infers.
//!
//! Noise is a hash of the seed, the ray and the range gate, so a run repeats
//! exactly and does not depend on how the host slices time. A clone of a radar
//! is its snapshot.

mod beam;
mod error;
#[cfg(test)]
mod fixtures;
mod lettering;
mod platform;
mod ppi;
mod scan;
mod spec;
mod tail;
mod trace;

pub use error::RadarError;
pub use platform::RadarPlatform;
pub use ppi::{PpiScreen, PpiStyle, ScopeUp};
pub use scan::{METERS_PER_NAUTICAL_MILE, RadarControls, Radial, WeatherRadar};
pub use spec::RadarSpec;
pub use tail::{
    OwnMotion, TailBeam, TailControls, TailGate, TailRadar, TailRay, TailScreen, TailSpec,
    TailView, WindEstimate, WindSheet,
};
