use glam::DVec3;
use sim_geo::BodyEllipsoid;

/// Whether the Earth hides a star in `direction` from `eye`, both ECEF.
///
/// The blocking surface is the WGS84 ellipsoid inflated by
/// `atmosphere_height_m`, as a spacecraft's star tracker excludes the limb's
/// air. An eye inside that layer (an aircraft) sees through the air above it,
/// so for it only the solid ellipsoid blocks; an eye below the ellipsoid sees
/// nothing.
pub(super) fn earth_blocks(
    eye_ecef: DVec3,
    direction_ecef: DVec3,
    atmosphere_height_m: f64,
) -> bool {
    match ray_hits_ellipsoid(eye_ecef, direction_ecef, atmosphere_height_m) {
        Some(hit) => hit,
        None => ray_hits_ellipsoid(eye_ecef, direction_ecef, 0.0).unwrap_or(true),
    }
}

/// Whether the ray from `eye` along `direction` meets the WGS84 ellipsoid
/// inflated by `height_m` ahead of the eye; `None` when the eye is on or
/// inside it.
fn ray_hits_ellipsoid(eye: DVec3, direction: DVec3, height_m: f64) -> Option<bool> {
    match BodyEllipsoid::WGS84.line_crossings(eye, direction, height_m) {
        None => Some(false),
        Some([near, _]) if near > 0.0 => Some(true),
        Some([_, far]) if far < 0.0 => Some(false),
        Some(_) => None,
    }
}

/// Whether a pixel coordinate, pixel centres on integers, falls on a
/// detector `extent` pixels across.
pub(super) fn on_detector(coordinate: f64, extent: u32) -> bool {
    coordinate >= -0.5 && coordinate < f64::from(extent) - 0.5
}
