//! Typed remote-control bridge for the Holybro X500 with Pilotage-style
//! operator takeover and link-loss neutral handover.
//!
//! Disabled by default so offline startup is unchanged. Enable via
//! `--remote-control [addr]` (TCP + UDP listener, default `127.0.0.1:45991`),
//! `--pilotage-bridge <addr>` (Pilotage `sim-video` TCP sidecar), or the Hub's
//! Controls tab toggle.

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod protocol;
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod safety;
#[cfg(not(target_arch = "wasm32"))]
mod server;
#[cfg(test)]
mod tests;

#[cfg(not(target_arch = "wasm32"))]
pub use protocol::RemoteTelemetry;
pub use safety::{AuthorityState, DEFAULT_LINK_LOSS_TIMEOUT, RemoteActionOutput, RemoteSafety};
#[cfg(not(target_arch = "wasm32"))]
pub use server::{DEFAULT_REMOTE_CONTROL_PORT, RemoteControlServer};
