//! Screen pixels and the points of the airframe that a camera sees in them.

use std::f64::consts::PI;

use glam::{DQuat, DVec3};

use crate::pick::Ray;

/// Camera and vehicle placement needed to cast a pick ray in the USD airframe rest frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirframeCamera {
    /// Camera eye position in body-fixed ECEF coordinates (metres).
    pub eye_ecef: DVec3,
    /// Camera orientation in ECEF (OpenGL convention: `+X` right, `+Y` up, `-Z` forward).
    pub orientation_ecef: DQuat,
    /// Vertical field of view (radians, strictly inside `(0, PI)`).
    pub fov_y_rad: f64,
    /// Vehicle centre-of-gravity position in ECEF coordinates (metres).
    pub vehicle_ecef: DVec3,
    /// Vehicle body-FRD (`+X` forward, `+Y` right, `+Z` down) to ECEF attitude quaternion.
    pub vehicle_attitude: DQuat,
    /// Offset in body FRD metres from vehicle CG to the drawn USD airframe origin.
    pub model_origin_from_cg_frd_m: DVec3,
}

/// An [`AirframeCamera`] that sees something, with a viewport.
struct View {
    camera: DQuat,
    vehicle: DQuat,
    /// The eye in the USD airframe rest frame.
    eye: DVec3,
    /// Half the width and half the height of what is seen a metre ahead.
    half: [f64; 2],
    size_px: [f64; 2],
}

impl View {
    fn of(camera: &AirframeCamera, surface_px: [u32; 2]) -> Option<Self> {
        let size_px = surface_px.map(f64::from);
        let [wide, high] = size_px;
        let sees = wide > 0.0
            && high > 0.0
            && camera.fov_y_rad > 0.0
            && camera.fov_y_rad < PI
            && camera.eye_ecef.is_finite()
            && camera.orientation_ecef.is_finite()
            && camera.vehicle_ecef.is_finite()
            && camera.vehicle_attitude.is_finite()
            && camera.model_origin_from_cg_frd_m.is_finite();
        let up = (camera.fov_y_rad * 0.5).tan();
        if !sees || !up.is_finite() || up <= 0.0 {
            return None;
        }
        let vehicle = unit_quat(camera.vehicle_attitude)?;
        let model_origin = camera.vehicle_ecef + vehicle * camera.model_origin_from_cg_frd_m;
        let eye = frd_to_usd(vehicle.inverse() * (camera.eye_ecef - model_origin));
        eye.is_finite().then_some(Self {
            camera: unit_quat(camera.orientation_ecef)?,
            vehicle,
            eye,
            half: [wide / high * up, up],
            size_px,
        })
    }
}

fn unit_quat(q: DQuat) -> Option<DQuat> {
    let len_sq = q.length_squared();
    (len_sq.is_finite() && len_sq > 1e-12).then(|| q.normalize())
}

fn frd_to_usd(v: DVec3) -> DVec3 {
    DVec3::new(v.y, v.x, -v.z)
}

/// The same exchange of axes the other way.
fn usd_to_frd(v: DVec3) -> DVec3 {
    frd_to_usd(v)
}

/// Casts a [`Ray`] in the USD airframe rest frame (`+X` right, `+Y` forward, `+Z` up) through
/// physical window pixel `cursor_px` inside a `surface_px` viewport.
///
/// Returns `None` for non-finite inputs, empty viewports, invalid fields of view, or
/// degenerate quaternions.
#[must_use]
pub fn ray_from_screen(
    camera: &AirframeCamera,
    cursor_px: [f64; 2],
    surface_px: [u32; 2],
) -> Option<Ray> {
    let view = View::of(camera, surface_px)?;
    let ([x, y], [wide, high], [across, up]) = (cursor_px, view.size_px, view.half);
    let (ndc_x, ndc_y) = (2.0 * (x / wide) - 1.0, 1.0 - 2.0 * (y / high));
    let ahead = DVec3::new(ndc_x * across, ndc_y * up, -1.0).normalize();
    let direction = frd_to_usd(view.vehicle.inverse() * (view.camera * ahead)).normalize_or_zero();
    (direction.is_finite() && direction.length_squared() > 0.5).then_some(Ray {
        origin: view.eye,
        direction,
    })
}

/// The pixel of a `surface_px` viewport in which `camera` sees `point`, a point of the USD
/// airframe rest frame: the one whose [`ray_from_screen`] meets it.
///
/// Returns `None` for a point outside of the viewport, and where there is no ray at all.
#[must_use]
pub fn screen_from_point(
    camera: &AirframeCamera,
    point: DVec3,
    surface_px: [u32; 2],
) -> Option<[f64; 2]> {
    let view = View::of(camera, surface_px)?;
    let from_eye = view.vehicle * usd_to_frd(point - view.eye);
    let seen = view.camera.inverse() * from_eye;
    let ahead_m = -seen.z;
    let ([wide, high], [across, up]) = (view.size_px, view.half);
    let x = (1.0 + seen.x / (ahead_m * across)) * wide / 2.0;
    let y = (1.0 - seen.y / (ahead_m * up)) * high / 2.0;
    let within = ahead_m > 0.0 && (0.0..wide).contains(&x) && (0.0..high).contains(&y);
    within.then_some([x, y])
}
