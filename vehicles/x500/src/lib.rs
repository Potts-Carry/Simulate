//! Holybro X500 V2 quadrotor vehicle crate (`vehicles/x500`).
//!
//! Generates the reproducible OpenUSD stage (`assets/x500.usda`) with sourced
//! Holybro X500 V2 dimensions, woven carbon-fiber plates/arms/landing gear,
//! brushless 2216 motors with exposed copper stator coils, twisted 1045 2-blade
//! propellers (`/X500/Rotors/Rotor0..3` matching PX4/Aviate Quad-X numbering),
//! Pixhawk 6X/6C autopilot, M9N V2 GPS mast, telemetry radio, 4S LiPo pack,
//! and a full 3-axis articulated EO/IR gimbal (`/X500/Gimbal/Base -> Yaw ->
//! Roll -> Pitch`).
//!
//! This crate intentionally carries zero `wgpu`, `sim-render`, or `sim-maplibre`
//! dependencies per `vehicles/skills.md` §2.2.

mod arms;
mod avionics;
pub mod dimensions;
mod frame;
mod gear;
mod gimbal;
mod mesh;
mod propulsion;
#[cfg(test)]
mod tests;
mod usda;

pub use dimensions::{
    ARM_XY_M, GIMBAL_OPTICAL_CENTER_M, GIMBAL_PITCH_PIVOT_M, GIMBAL_ROLL_PIVOT_M,
    GIMBAL_YAW_PIVOT_M, GPS_PUCK_TOP_Z_M, LANDING_GEAR_HEIGHT_M, PROP_RADIUS_M, ROTOR_HUB_Z_M,
    ROTOR_SPECS, RotorSpec, SKID_CONTACT_Z_M, WHEELBASE_DIAGONAL_M,
};
pub use mesh::{X500ControlJoint, X500Material, X500MeshPrim, X500MeshVertex, X500PartRole};
pub use usda::{X500UsdError, x500_mesh_prims, x500_usda};
