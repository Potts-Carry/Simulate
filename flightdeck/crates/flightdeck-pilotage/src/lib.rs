//! Thin EFB-to-Pilotage GCS adapter keeping `flightdeck-core` 100% decoupled from `pilotage-*`.
//!
//! Provides [`EfbGcsMonitor`] and [`VehicleTakeoverSlot`] to switch monitored vehicles across
//! simulated (`pilotage-host-core`) and real DJI (`session-host --adapter dji`) endpoints while
//! tracking real fenced [`pilotage_protocol::Generation`] control leases and enforcing strict
//! single-vehicle release-before-take semantics.

mod error;
mod monitor;

pub use error::PilotageAdapterError;
pub use monitor::{
    ControlLeaseState, EfbGcsMonitor, VehicleEndpointKind, VehicleEndpointSpec, VehicleTakeoverSlot,
};
pub use pilotage_client_session::{ClientAction, ClientConfig, ClientEngine, ClientPhase};
pub use pilotage_protocol::{DIRECT_SCOPE, Generation, MOTION_SCOPE, ScopeId, VehicleId};
