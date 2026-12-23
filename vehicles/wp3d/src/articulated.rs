//! Articulated flight control surfaces (4-segment Lockheed-Fowler flaps, ailerons,
//! elevators, rudder, trim tabs), dual-wheel tricycle landing gear & doors, open wheel
//! wells, and flight-deck hurricane windshield wipers.

mod bays;
mod gear;
mod motion;
mod surfaces;
mod wipers;

use crate::mesh::Wp3dMeshPrim;

pub use motion::{Wp3dGearPose, lf_radome_offset_m};

/// Rest pitch angle of the Hamilton Standard `54H60-77` propeller blades at 0.75R, degrees.
pub const WP3D_BLADE_REST_DEG: f32 = 24.0;

/// Full aft translation of the Lockheed-Fowler flaps at 100% landing extension, metres.
pub const FOWLER_TRAVEL_M: f32 = 0.62;

/// Builds all articulated flight surfaces, landing gear assemblies, wheel wells, doors, and wipers.
pub(crate) fn articulated_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(96);
    bays::build_wheel_wells_and_doors(&mut prims);
    gear::build_tricycle_gear(&mut prims);
    surfaces::build_control_surfaces(&mut prims);
    wipers::build_windshield_wipers(&mut prims);
    prims
}
