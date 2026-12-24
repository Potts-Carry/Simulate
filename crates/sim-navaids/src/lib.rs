//! Radio navigation receivers that know only what their antennas pick up.
//!
//! The stations stand where the FAA and OurAirports list them, and each radiates a power
//! usual for its class. A signal crosses the simulated world on its way to the aircraft:
//! distance, hills and the bulge of the Earth weaken it ([`sim_rf::terrain_loss_db`]), and
//! another station on the channel can garble it. A receiver that hears too little, or two
//! stations at once, raises its flag.
//!
//! - [`NavReceiver::listen`] hears a VOR or an instrument landing system: [`Reception`].
//! - [`NavReceiver::range`] asks a DME for its slant range: [`DmeReading`].
//! - [`direction`] turns to an NDB: [`AdfReading`]. [`seek_ndb`] tries every channel.
//! - [`lamps`] lights over a marker beacon: [`MarkerLamps`].
//!
//! Voice, Morse audio, back courses, notices to airmen and the scalloping that buildings
//! put on a beam lie outside the model.

mod beacon;
mod catalog;
mod error;
mod ils;
mod listener;
mod paths;
mod receiver;
#[cfg(test)]
mod stage;
mod station;
mod vor;

pub use beacon::{
    AdfReading, DmeReading, MarkerLamps, MarkerSensitivity, direction, lamps, seek_ndb,
};
pub use error::NavaidError;
pub use ils::{GLIDE_FULL_SCALE_DDM, LOCALIZER_FULL_SCALE_DDM};
pub use listener::{Listener, RunwayInUse};
pub use receiver::{Field, NavReceiver, Reception};
