//! Radio physics that every set in the simulator shares.
//!
//! A transmitter's power leaves through an antenna ([`two_way_response`],
//! [`PulsedRadar`]), travels over a bent Earth ([`BentEarth`],
//! [`GroundTrack`]), fades in and echoes from rain ([`Scatter`]), and echoes
//! from sea and land ([`RadarSurface`]). A signal that is only sent one way ([`LinkBudget`])
//! loses what distance and the ground in between take ([`free_space_loss_db`],
//! [`terrain_loss_db`]). A receiver sees what comes back through its own noise
//! ([`GateNoise`]), and through whatever else is on the air in its band ([`Emitter`],
//! [`Arrival`]). A [`PassiveReceiver`] monitors a band without transmitting and
//! triangulates emitters from rolling bearings.
//!
//! The crate reads the true world through an [`RfScene`] and hands out powers
//! and echoes. A set built on it shows its crew only what its receiver makes of
//! them.

mod decibel;
mod emitter;
mod error;
#[cfg(test)]
mod fixtures;
mod link;
mod passive;
mod path;
mod precipitation;
mod pulsed;
mod receiver;
mod scene;
mod surface;

pub use decibel::{from_db, to_db};
pub use emitter::{Arrival, Band, Emitter};
pub use error::RfError;
pub use link::{Antenna, LinkBudget, free_space_loss_db, receiver_noise_dbm, terrain_loss_db};
pub use passive::{
    BearingLine, EmitterFix, EmitterTrack, Intercept, PassiveReceiver, PassiveSpec, triangulate,
};
pub use path::{BentEarth, GroundTrack, Sightline};
pub use precipitation::{
    ICE_FALL_M_S, RainLoss, RainReflectivity, Scatter, fall_speed_m_s, rain_fall_m_s,
};
pub use pulsed::{PulsedRadar, two_way_response};
pub use receiver::{GateNoise, detection_ratio};
pub use scene::RfScene;
pub use surface::{
    OpenSea, RadarSurface, SceneryTerrain, SurfaceKind, SurfacePatch, land_backscatter_db,
    sea_backscatter_db, sea_state_from_wind,
};
