//! Sans-IO electromagnetic spectrum operations (EMSO) simulation crate.
//!
//! Models radar detection, electronic support measures (ESM) intercept and bearing,
//! stand-off/self-protection jamming (`J/S`, `SNR`/`SINR`, detection probability), and
//! GNSS jamming/spoofing impairment hooks directly compatible with `sim-link` and
//! `Navigate`. Enforces OMS SAIF shared-aperture arbitration (`BlankingPulse` and
//! `TransmitInhibit` Jam Look-Thru) via [`sim_oms::ApertureArbiter`] and delegates
//! RF channel closure to [`sim_oms::LinkEmulatorPort`] and `world-propagation`.

mod engine;
mod error;
mod evaluators;
mod propagation;
#[cfg(test)]
mod tests;
mod types;

pub use engine::{EmsoWorld, EmsoWorldSnapshot};
pub use error::EmsoError;
pub use propagation::{
    bearing_deg_true, dbm_to_mw, detection_probability_from_sinr, free_space_path_loss_db,
    mw_to_dbm, path_loss_db, radar_echo_rx_power_dbm, slant_range_m, thermal_noise_dbm,
};
pub use types::{
    EmitterKind, EmitterSpec, EmsoFaction, EmsoStepReport, EsmInterceptEvent, GnssImpairmentHook,
    RadarTrackObservation, ReceiverSpec,
};
