//! Transponders and position broadcasts that get through only as far as radio carries them.
//!
//! - [`Transponder`] answers the beacon radars of the FAA's airports. Each turns its beam at
//!   its own pace, and only a beam that sweeps over the aircraft and reaches it over the
//!   terrain makes the reply lamp light.
//! - [`BroadcastReceiver`] hears other aircraft tell their position ([`Broadcast`]): the
//!   1090 MHz squitters of ADS-B, and the short-range identification of small drones.
//!
//! Links are worked out over the simulated terrain by [`sim_rf::LinkBudget`]. An aircraft's
//! antenna is stronger to some sides than to others, so every sweep and every broadcast
//! fades by its own draw. The draws repeat from run to run.
//!
//! What a ground radar makes of the replies, garbling by other aircraft, radars of the en
//! route network and rebroadcasts from the ground lie outside the model.

mod broadcast;
mod error;
mod fade;
mod radar;
#[cfg(test)]
mod stage;
mod transponder;

pub use broadcast::{Broadcast, BroadcastReceiver};
pub use error::TransponderError;
pub use transponder::{Mode, Transponder};
