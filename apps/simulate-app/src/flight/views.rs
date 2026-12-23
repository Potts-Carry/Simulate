//! The flying vehicle's own camera views and chase distance.

use sim_core::{AirframeArticulation, CameraPoseEcef, VirtualCameraSpec};
use sim_geo::BodyEllipsoid;
use sim_render::Camera;
use sim_scenario::OperatorViewportMode;

use super::Flight;
use super::display;
use super::mode::Mode;
use crate::camera_view::{
    DEFAULT_CHASE_BACK_UP_M, camera_from_posed_spec, pilot_eye_mount_with_override,
    vehicle_camera_suite, viewport_camera_for,
};
use crate::error::AppSimError;

/// The chase camera's distance behind and above `Raketa`'s centre of gravity,
/// metres: far enough to hold the whole hull in view.
const SPACE_CHASE_BACK_UP_M: (f64, f64) = (45.0, 4.0);

impl Flight {
    /// The free-flight vehicle's own camera views from its package, none in a scenario.
    #[must_use]
    pub fn vehicle_cameras(&self) -> &[VirtualCameraSpec] {
        match &self.mode {
            Mode::Free { vehicle, .. } => vehicle
                .external_slot()
                .and_then(|slot| self.liveries.external_meta(slot))
                .map_or_else(
                    || vehicle_camera_suite(*vehicle).cameras.as_slice(),
                    |meta| meta.camera_suite.cameras.as_slice(),
                ),
            Mode::Scenario(_) | Mode::Space(_) => &[],
        }
    }

    /// How far behind and above the vehicle the chase camera rides, metres.
    pub(super) fn chase_back_up_m(&self) -> (f64, f64) {
        match &self.mode {
            Mode::Free { vehicle, .. } => vehicle
                .external_slot()
                .and_then(|slot| self.liveries.external_meta(slot))
                .map_or_else(
                    || vehicle_camera_suite(*vehicle).chase_back_up_m,
                    |meta| meta.camera_suite.chase_back_up_m,
                ),
            Mode::Scenario(_) => DEFAULT_CHASE_BACK_UP_M,
            Mode::Space(_) => SPACE_CHASE_BACK_UP_M,
        }
    }

    /// `spec` placed on the displayed vehicle over `body`, its body-mounted offsets
    /// measured from the drawn airframe's origin. Views from outside are steadied.
    #[must_use]
    pub fn virtual_camera(
        &mut self,
        body: BodyEllipsoid,
        spec: &VirtualCameraSpec,
    ) -> Option<Camera> {
        let shown = self.display_vehicle_state();
        let cg_body_m = -self.model_origin_from_cg_frd_m();
        let posed = self
            .spectator
            .pose_and_intrinsics_on(spec, &body, &shown, cg_body_m)
            .ok()?;
        Some(camera_from_posed_spec(posed))
    }

    /// Aboard pilot eye pose in body-fixed ECEF coordinates, the eye mounted on the drawn
    /// airframe.
    pub fn aboard_eye_pose(&self) -> Result<CameraPoseEcef, AppSimError> {
        match &self.mode {
            Mode::Free { vehicle, world, .. } => {
                let ext_eye = vehicle
                    .external_slot()
                    .and_then(|slot| self.liveries.external_meta(slot))
                    .map(|m| m.pilot_eye_frd_m);
                Ok(pilot_eye_mount_with_override(*vehicle, ext_eye)
                    .pose(&world.truth_state(), -self.model_origin_from_cg_frd_m()))
            }
            Mode::Scenario(run) => Ok(run.eye_pose()?),
            Mode::Space(world) => Ok(world.eye_pose()),
        }
    }

    /// Camera positioned for `viewport_mode` on [`Self::display_vehicle_state`], the views
    /// from outside holding steady through gusts.
    pub fn display_camera(
        &self,
        viewport_mode: OperatorViewportMode,
    ) -> Result<Camera, AppSimError> {
        let exact = self.vehicle_state();
        let shown = self.display_vehicle_state();
        let aboard = display::reanchor(self.aboard_eye_pose()?, &exact, &shown);
        Ok(viewport_camera_for(
            viewport_mode,
            self.profile(),
            self.chase_back_up_m(),
            &self.spectator.steadied(&shown),
            aboard,
        ))
    }

    /// Stores the live payload gimbal orientation and zoom factor drawn on the airframe
    /// and forwards it to the active `AviateX500Rig` plant when flying the X500.
    pub fn set_gimbal_articulation(
        &mut self,
        pan_rad: f64,
        tilt_rad: f64,
        roll_rad: f64,
        zoom_factor: f64,
    ) {
        let sanitized = [
            if pan_rad.is_finite() { pan_rad } else { 0.0 },
            if tilt_rad.is_finite() { tilt_rad } else { 0.0 },
            if roll_rad.is_finite() { roll_rad } else { 0.0 },
            if zoom_factor.is_finite() {
                zoom_factor.max(1.0)
            } else {
                1.0
            },
        ];
        self.gimbal_articulation = sanitized;
        if let Mode::Free { world, .. } = &self.mode
            && let Some(session) = world.session()
        {
            let [pan, tilt, roll, zoom] = sanitized;
            session.block().queue_gimbal_state(pan, tilt, roll, zoom);
        }
    }

    /// Queues a remote/Xbox flight-control command onto the active `AviateX500Rig`.
    pub fn queue_x500_command(&self, command: super::plant_block::X500Command) {
        if let Mode::Free { world, .. } = &self.mode
            && let Some(session) = world.session()
        {
            session.block().queue_x500_command(command);
        }
    }

    /// Articulation with the propeller advanced smoothly through the current sub-tick phase
    /// and live gimbal orientation applied.
    #[must_use]
    pub fn display_articulation(&self) -> AirframeArticulation {
        let mut art = display::advance_propeller(
            self.articulation(),
            self.display_phase(),
            self.mode.period().as_seconds(),
        );
        art.instrument_needles = self.gauges.needles();
        let [pan, tilt, roll, zoom] = self.gimbal_articulation;
        art.gimbal_pan_rad = pan;
        art.gimbal_tilt_rad = tilt;
        art.gimbal_roll_rad = roll;
        art.gimbal_zoom_factor = zoom;
        art
    }
}
