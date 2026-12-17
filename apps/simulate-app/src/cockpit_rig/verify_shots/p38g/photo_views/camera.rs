//! Reproduce off-axis plate coordinates with a symmetric pinhole and an
//! integer film crop. No resize or perspective transform follows projection.

use std::path::Path;

use glam::{DMat3, DQuat, DVec3};
use sim_scenario::OperatorViewportMode;

use crate::cockpit_rig::verify_shots::{VerifyHarness, poll_gpu};
use crate::error::AppSimError;
use crate::sky_rig::SkyFrame;

/// A camera placed in the aircraft's own axes (`x` right, `y` forward, `z` up
/// from the model's origin), looking `yaw_deg` right of the nose and
/// `pitch_deg` up, with a vertical field `fov_y_deg`.
pub(super) struct AirframeCamera {
    pub(super) eye_m: [f64; 3],
    yaw_deg: f64,
    pitch_deg: f64,
    roll_deg: f64,
    pub(super) fov_y_deg: f64,
    pub(super) shift_2x_px: [i32; 2],
}

/// Z-4986 includes the caption. See vehicles/tools/p38g_survey.py for the
/// registration of the board, frame silhouettes and fixed stereo ties.
/// Absolute range depends on the transferred board and frame dimensions.
pub(super) const Z4986_CAMERA: AirframeCamera = AirframeCamera {
    eye_m: [0.01112543, -0.44038754, 1.20311410],
    yaw_deg: -0.14725266,
    pitch_deg: -39.43773606,
    roll_deg: 1.10374794,
    fov_y_deg: 34.64786399,
    shift_2x_px: [56, 53],
};

/// T.O. 01-75FB-1 fig. 9. The crop starts at (71, 61) on PDF page
/// 13 at 72 dpi. The lamp case, fasteners and oxygen gauge constrain
/// the view independently of the tank selector discs.
pub(super) const LEFT_REAR: AirframeCamera = AirframeCamera {
    eye_m: [-0.20250580, -0.14291725, 0.76864223],
    yaw_deg: -28.92095566,
    pitch_deg: -70.80275519,
    roll_deg: -60.25831852,
    fov_y_deg: 21.32478192,
    shift_2x_px: [-1, 7],
};

impl AirframeCamera {
    pub(super) fn axes(&self) -> (DVec3, DVec3, DVec3) {
        let (yaw, pitch) = (self.yaw_deg.to_radians(), self.pitch_deg.to_radians());
        let forward = DVec3::new(
            yaw.sin() * pitch.cos(),
            yaw.cos() * pitch.cos(),
            pitch.sin(),
        );
        let right = forward.cross(DVec3::Z).normalize_or(DVec3::X);
        let up = right.cross(forward);
        let (s, c) = self.roll_deg.to_radians().sin_cos();
        (right * c - up * s, up * c + right * s, forward)
    }
}

/// Shift is in pixels on the double-resolution render, right and down.
/// Film aperture, cropping and lens decentring cannot be separated here.
pub(super) fn wing_cameras() -> [(&'static str, [u32; 2], AirframeCamera); 2] {
    [
        (
            "left",
            [600, 786],
            AirframeCamera {
                eye_m: [-0.60462918, -0.55680027, 1.10899708],
                yaw_deg: 36.95440791,
                pitch_deg: -34.38765118,
                roll_deg: -5.65789126,
                fov_y_deg: 42.73093131,
                shift_2x_px: [33, -26],
            },
        ),
        (
            "right",
            [580, 758],
            AirframeCamera {
                eye_m: [0.60899039, -0.52530533, 1.06936379],
                yaw_deg: -38.12880949,
                pitch_deg: -28.89985821,
                roll_deg: 4.92681994,
                fov_y_deg: 41.23960036,
                shift_2x_px: [-75, -43],
            },
        ),
    ]
}

/// Draws the cockpit from `camera`.
fn render(
    h: &mut VerifyHarness,
    camera: &AirframeCamera,
    sun_ecef: DVec3,
    crop: Option<[u32; 2]>,
    out: &Path,
) -> Result<(), AppSimError> {
    let sky = SkyFrame::fixed_sun(h.flight.world().body(), sun_ecef);
    let (right, up, forward) = camera.axes();
    let height = f64::from(h.size_px[1]);
    let scan = crop.map_or(height, |[_, y]| f64::from(y));
    let tangent = (camera.fov_y_deg.to_radians() * 0.5).tan() * height / scan;
    for _ in 0..35 {
        let state = h.flight.display_vehicle_state();
        // Model axes (x right, y forward, z up) to body FRD, then ECEF.
        let to_ecef = |v: DVec3| state.attitude * DVec3::new(v.y, v.x, -v.z);
        let mut cam = h.flight.display_camera(OperatorViewportMode::Cockpit)?;
        let origin = state.position_ecef + state.attitude * h.flight.model_origin_from_cg_frd_m();
        cam.near_m = 0.012;
        cam.pose.position_ecef = origin + to_ecef(DVec3::from_array(camera.eye_m));
        // Camera-local axes: x right, y up, z back.
        let axes = DMat3::from_cols(to_ecef(right), to_ecef(up), to_ecef(-forward));
        cam.pose.orientation = DQuat::from_mat3(&axes).normalize();
        cam.fov_y_rad = 2. * tangent.atan();
        let _globe = h
            .rig
            .prepare_frame(&h.gpu.queue, h.size_px, &h.flight, &cam, &sky, &[])?;
        poll_gpu(&h.gpu)?;
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let quads = h.rig.overlay_quads(h.flight.world());
    let Some(size) = crop else {
        return h.composite_to_png(&quads, out);
    };
    let rgba = h.composite_rgba(&quads)?;
    let [w, hgt] = h.size_px;
    let image =
        image::RgbaImage::from_raw(w, hgt, rgba).ok_or_else(|| AppSimError::Screenshot {
            detail: format!("invalid overscan buffer for {}", out.display()),
        })?;
    let [x, y] = camera.crop_origin([w, hgt], size)?;
    let output = image::imageops::crop_imm(&image, x, y, size[0], size[1]).to_image();
    crate::gallery::save_png(out, size, output.into_raw())
}

pub(super) fn draw_from_airframe(
    h: &mut VerifyHarness,
    camera: &AirframeCamera,
    sun: DVec3,
    out: &Path,
) -> Result<(), AppSimError> {
    render(h, camera, sun, None, out)
}

impl AirframeCamera {
    pub(super) fn target(&self, [x, y]: [u32; 2]) -> [u32; 2] {
        let [dx, dy] = self.shift_2x_px.map(i32::unsigned_abs);
        [2 * (x + dx), 2 * (y + dy)]
    }

    pub(super) fn crop_origin(
        &self,
        frame: [u32; 2],
        size: [u32; 2],
    ) -> Result<[u32; 2], AppSimError> {
        let distance = |frame: u32, n: u32, d: i32| {
            let margin = frame.checked_sub(n)?;
            let offset = (margin / 2).checked_add_signed(d.checked_neg()?)?;
            (offset <= margin).then_some(offset)
        };
        let [w, h] = frame;
        let [a, b] = size;
        let [dx, dy] = self.shift_2x_px;
        distance(w, a, dx)
            .zip(distance(h, b, dy))
            .map(|(x, y)| [x, y])
            .ok_or_else(|| AppSimError::Screenshot {
                detail: format!("scan {size:?} at {:?} outside {frame:?}", self.shift_2x_px),
            })
    }

    pub(super) fn capture(
        &self,
        h: &mut VerifyHarness,
        scan: [u32; 2],
        sun: DVec3,
        out: &Path,
    ) -> Result<(), AppSimError> {
        render(h, self, sun, Some(scan.map(|x| 2 * x)), out)
    }
}
pub(super) const FACES: AirframeCamera = AirframeCamera {
    eye_m: [0.0, 0.63246, 0.38411],
    yaw_deg: 0.0,
    pitch_deg: -5.75,
    shift_2x_px: [0, 0],
    fov_y_deg: 107.5,
    roll_deg: 0.0,
};

// Fit to the fasteners on the surviving panel. Round the principal point
// to the same half-pixel lattice as the other inspection cameras.
#[cfg(test)]
pub(super) fn detached() -> AirframeCamera {
    AirframeCamera {
        eye_m: [0.39236582, -1.00440383, 0.44663619],
        yaw_deg: -11.31566278,
        pitch_deg: -2.33382563,
        roll_deg: 1.03743971,
        fov_y_deg: 17.14740513,
        shift_2x_px: [9, -51],
    }
}
