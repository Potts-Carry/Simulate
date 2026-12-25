//! Projecting screen cursor coordinates into airframe rest-frame pick rays.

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

fn unit_quat(q: DQuat) -> Option<DQuat> {
    let len_sq = q.length_squared();
    (len_sq.is_finite() && len_sq > 1e-12).then(|| q.normalize())
}

fn frd_to_usd(v: DVec3) -> DVec3 {
    DVec3::new(v.y, v.x, -v.z)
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
    let [cx, cy] = cursor_px;
    let [sw_u, sh_u] = surface_px;
    if sw_u == 0
        || sh_u == 0
        || !cx.is_finite()
        || !cy.is_finite()
        || !camera.fov_y_rad.is_finite()
        || camera.fov_y_rad <= 0.0
        || camera.fov_y_rad >= PI
        || !camera.eye_ecef.is_finite()
        || !camera.orientation_ecef.is_finite()
        || !camera.vehicle_ecef.is_finite()
        || !camera.vehicle_attitude.is_finite()
        || !camera.model_origin_from_cg_frd_m.is_finite()
    {
        return None;
    }
    let cam_q = unit_quat(camera.orientation_ecef)?;
    let veh_q = unit_quat(camera.vehicle_attitude)?;
    let sw = f64::from(sw_u);
    let sh = f64::from(sh_u);
    let ndc_x = 2.0 * (cx / sw) - 1.0;
    let ndc_y = 1.0 - 2.0 * (cy / sh);
    let tan_half_y = (camera.fov_y_rad * 0.5).tan();
    if !tan_half_y.is_finite() || tan_half_y <= 0.0 {
        return None;
    }
    let aspect = sw / sh;
    let dir_cam = DVec3::new(ndc_x * aspect * tan_half_y, ndc_y * tan_half_y, -1.0).normalize();
    let dir_ecef = cam_q * dir_cam;
    let model_origin_ecef = camera.vehicle_ecef + veh_q * camera.model_origin_from_cg_frd_m;
    let inv_veh = veh_q.inverse();
    let origin = frd_to_usd(inv_veh * (camera.eye_ecef - model_origin_ecef));
    let direction = frd_to_usd(inv_veh * dir_ecef).normalize_or_zero();
    (origin.is_finite() && direction.is_finite() && direction.length_squared() > 0.5)
        .then_some(Ray { origin, direction })
}
