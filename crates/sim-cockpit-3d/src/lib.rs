//! Graphics-free 3D cockpit interaction: schema validation, live part poses, ray picking,
//! and pointer-to-[`sim_core::ControlWork`] gesture mapping.
//!
//! Any aircraft package that provides a [`sim_aircraft_systems::Cockpit`] inventory and a
//! `cockpit/controls.json` (schema v1) manifest can build a [`CockpitScene`]. Every state
//! change leaves as a [`sim_core::CrewAction::WorkControl`] for the cockpit's own rules.

mod error;
mod geometry;
mod hands;
mod pick;
mod pose;
mod schema;

#[cfg(test)]
mod tests;

pub use error::Cockpit3dError;
pub use geometry::CockpitScene;
pub use hands::{PointerEvent, PointerSession};
pub use pick::{HitTarget, PickHit, Ray};
pub use pose::PoseBuffer;
