//! Simulate: composite split-viewport cockpit for desktop (`Metal/Vulkan/DX12`)
//! and the browser (`WebGPU`, falling back to `WebGL2`), integrating `maplibre-rs`
//! (`TruthSceneMap` + avionics-preset instrument maps), `Indicate` PFD/HSI/HUD and 3D
//! volumetric scenes, `SimSupervisor`, JSBSim aircraft, and Tier-0 `Aviate`.
//!
//! [`run`] is the whole program; an executable only calls it, with the [`Equipment`] it
//! installs in aircraft of its choice.

mod airport_lighting_rig;
mod app;
mod atmosphere_rig;
mod avionics;
mod avionics_panel;
#[cfg(not(target_arch = "wasm32"))]
pub mod bench;
mod camera_view;
mod chain_avionics;
mod cockpit_rig;
mod controls;
mod efb_plan;
mod environment;
mod equipment;
mod error;
mod esc_menu;
mod flight;
#[cfg(not(target_arch = "wasm32"))]
mod flock_bridge;
#[cfg(not(target_arch = "wasm32"))]
mod flock_demo;
#[cfg(not(target_arch = "wasm32"))]
mod flock_lockstep;
#[cfg(not(target_arch = "wasm32"))]
mod flock_mission_clips;
#[cfg(not(target_arch = "wasm32"))]
mod flock_showcase;
#[cfg(not(target_arch = "wasm32"))]
mod flock_videos;
#[cfg(not(target_arch = "wasm32"))]
mod gallery;
mod gamepad;
mod hangar;
mod host_guidance;
#[cfg(not(target_arch = "wasm32"))]
mod hurricane_mission;
mod keyboard;
mod livery_session;
mod map_rig;
mod npc_fleet;
mod page_map;
mod page_status;
mod panel_desk;
mod platform;
mod remote_control;
mod sensor_bus;
mod sky_rig;
#[cfg(not(target_arch = "wasm32"))]
mod storm_pilot;
mod supervisor_rig;
mod telemetry;
mod vehicles;
mod weather_rig;
#[cfg(not(target_arch = "wasm32"))]
mod weather_showcase;
mod world_surface;

#[cfg(test)]
mod tests;

pub use avionics_panel::{
    AvionicsPanel, CockpitScreen, Finger, FingerPhase, PanelFrame, PanelMaps, ScreenPicture,
    ScreenPlace, ScreenTouch, Unit,
};
pub use equipment::Equipment;
pub use platform::run;
