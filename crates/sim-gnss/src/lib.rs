//! A satellite navigation receiver that knows only the signals its antenna picks up.
//!
//! The satellites fly the slots that the GPS Standard Positioning Service Performance
//! Standard (5th edition, 2020) lays down, and each comes in as strong as IS-GPS-200 has it at
//! its height above the horizon. [`Receiver::advance`] works out for every one of
//! them how far it stands over the noise and over other transmitters
//! ([`sim_rf::Emitter`]), keeps or loses it ([`SatelliteInView`]), and says how well the ones
//! it keeps fix the position ([`Solution`]). [`outlook`] foretells that for another place and
//! time.
//!
//! The slots are the published ones and not where the satellites of a given day are, so a
//! number names a slot. Hills that hide a satellite, reflections, other constellations and
//! signals that imitate a satellite lie outside the model.

mod antenna;
mod constellation;
mod receiver;
mod solution;

pub use receiver::{Receiver, SatelliteInView, Stage, outlook};
pub use solution::{Bounds, Solution};
