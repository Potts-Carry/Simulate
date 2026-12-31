//! Geodesy on a reference ellipsoid: the Earth, the Moon and Mars with their gravity,
//! geodetic and body-fixed coordinates, local tangent frames, and where a ray meets the ground.
//!
//! All positions are `f64` body-fixed metres. Use [`wgs84_inverse`] for Earth surface
//! courses and distances or `great-circle` for a spherical body.

mod body;
mod ellipsoid;
mod frame;
mod inverse;
mod ray;

pub use body::BodyEllipsoid;
pub use ellipsoid::{
    Geodetic, WGS84_A, WGS84_B, WGS84_E2, WGS84_F, ecef_to_geodetic, ecef_to_vec3,
    geodetic_to_ecef, vec3_to_ecef,
};
pub use frame::LocalFrame;
pub use inverse::{InverseGeodesic, wgs84_inverse};
