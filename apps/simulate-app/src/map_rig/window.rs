//! Submission of the primary scenery eye and independent optical views.

use std::time::Duration;

use sim_core::{SensorExposureEvent, VirtualCameraSpec};
use sim_geo::BodyEllipsoid;
use sim_maplibre::{
    CockpitDeviceTier, ConformalFrameStamp, SlotCameraRole, TruthSceneFrame, TruthSlotMask,
    ViewSlotMask,
};
use sim_scenario::OperatorViewportMode;

use super::{MapFrameInput, MapLibreRig, aircraft, stamps};
use crate::error::AppSimError;

/// Actual scenery submitted, including fallback when a requested reuse failed.
#[derive(Clone, Copy)]
pub(crate) struct WindowFrame {
    /// True when the world was drawn again.
    pub(crate) fresh: bool,
    /// Physical pixels in the submitted 3D eye.
    pub(crate) size: [u32; 2],
}

/// Camera poses of the slots drawn in one frame.
struct SlotStamps {
    otw: Option<ConformalFrameStamp>,
    sensor: Option<ConformalFrameStamp>,
}

impl MapLibreRig {
    /// Whether the graphics driver can't draw clouds, known after the first 3D picture.
    pub fn clouds_refused(&self) -> bool {
        self.truth.clouds_refused()
    }

    /// The slots to draw. The operator's `own_eye` in the sensor slot replaces
    /// the window's.
    fn window_mask(
        &mut self,
        input: &MapFrameInput<'_>,
        own_eye: bool,
        poses_changed: bool,
    ) -> Result<TruthSlotMask, AppSimError> {
        self.truth_shown = input.supervisor.viewport_mode() != OperatorViewportMode::ChartMap;
        let size = crate::app::surface_scale::fit_scenery(self.otw_px(), input.scenery_pixels);
        let resize = size != self.truth.otw_size();
        // A new baseline (e.g. the normal 30 Hz cap) forces a fresh image.
        // Adaptive rung changes already wait for a scheduled fresh draw.
        let reset = resize || input.reset_scenery_history;
        let otw =
            self.truth_shown && !own_eye && (reset || poses_changed || !self.retain_window(input));
        if (otw || own_eye) && reset {
            if resize {
                let [w, h] = size;
                self.truth.resize_otw(w, h)?;
            }
            self.invalidate_window_history();
        }
        Ok(TruthSlotMask {
            otw,
            sensor: own_eye
                || (!input.sensor_exposures.is_empty()
                    && self.tier.tier != CockpitDeviceTier::Handheld),
        })
    }

    /// Stands the window's eye at the shown instant and a sensor aboard at its exposure.
    /// The operator's `own_eye` is the window's eye drawn in the sensor's slot.
    fn slot_stamps(
        &mut self,
        input: &MapFrameInput<'_>,
        (body, spec): (BodyEllipsoid, &VirtualCameraSpec),
        exposure: Option<&SensorExposureEvent>,
        mask: TruthSlotMask,
        own_eye: bool,
    ) -> Result<SlotStamps, AppSimError> {
        let undulation_m = self.undulation_at(input.vehicle.position_ecef);
        let eye_px = if own_eye {
            self.truth.sensor_size()
        } else {
            self.truth.otw_size()
        };
        let eye = (mask.otw || own_eye)
            .then(|| {
                let camera = &input.otw_camera;
                stamps::build_camera_stamp(input.timestamp, camera, eye_px, undulation_m)
            })
            .transpose()?;
        let exposed = exposure
            .map(|exp| {
                let spectator = &mut self.spectator;
                stamps::sensor_exposure_stamp(spectator, body, spec, exp, undulation_m)
            })
            .transpose()?;
        Ok(SlotStamps {
            otw: eye.filter(|_| mask.otw),
            sensor: exposed.or(eye.filter(|_| own_eye)),
        })
    }

    /// Submit the selected truth slots and report the actual primary eye, if visible.
    pub(super) fn step_truth_world(
        &mut self,
        input: &MapFrameInput<'_>,
        sim_dur: Duration,
    ) -> Result<Option<WindowFrame>, AppSimError> {
        let mode = input.supervisor.viewport_mode();
        let exposure = input.sensor_exposures.last();
        self.sync_ownship_visual(input)?;
        self.show_cockpit_screens(input)?;
        let lamps = &input.cockpit_lamps;
        self.truth.light_ownship_lamps(lamps.prims, &lamps.light)?;
        let poses_changed = self.sync_cockpit_3d_poses()?;
        let (cam_body, cam_spec) = input
            .supervisor
            .active_virtual_camera_on_body(input.profile);
        // A camera outside the aircraft or at a seat is the operator's own eye, not a sensor
        // aboard: it is drawn with every frame, at the state the window shows.
        let own_eye = self.truth_shown
            && mode == OperatorViewportMode::SensorAperture
            && cam_spec.airframe.is_operator_eye();
        let mask = self.window_mask(input, own_eye, poses_changed)?;
        let view_px = own_eye.then(|| self.truth.otw_size());
        self.truth.set_operator_view(view_px)?;
        let exposure = exposure.filter(|_| mask.sensor && !own_eye);
        let window = self.truth_shown.then(|| WindowFrame {
            fresh: mask.otw || own_eye,
            size: self.truth.otw_size(),
        });
        if !mask.otw && !mask.sensor && input.extra_camera_slots.is_empty() {
            return Ok(window);
        }
        self.show_radar_screens(input)?;
        let undulation_m = self.undulation_at(input.vehicle.position_ecef);
        let camera = (cam_body, &cam_spec);
        let stamps = self.slot_stamps(input, camera, exposure, mask, own_eye)?;
        let truth_entities = input.supervisor.truth_entities(ViewSlotMask::ALL);
        let aircraft = aircraft::scene_aircraft(
            input,
            &truth_entities,
            &mut self.truth,
            &mut self.npc_models,
            exposure.map(|exp| &exp.state),
            sim_dur.as_secs_f64(),
            undulation_m,
        )?;
        let sensor_role = aircraft::virtual_camera_role(&cam_spec);
        let window_role = if mode == OperatorViewportMode::SensorAperture {
            sensor_role
        } else {
            self.window_role(input)
        };
        let polar_runway = input.supervisor.active_landing_runway(input.profile);
        input.apply_runway_lighting(&mut self.truth, polar_runway.as_ref());
        self.truth.update_runway_light_profile(&self.surface.read());
        self.truth.render_frame_slots(
            TruthSceneFrame {
                timestamp: sim_dur,
                otw_stamp: stamps.otw,
                stereo_right_stamp: None,
                sensor_stamp: stamps.sensor,
                extra_camera_slots: input.extra_camera_slots,
                entities: &truth_entities,
                aircraft: &aircraft,
                ownship_camera_roles: &[
                    (self.truth.otw_slot(), window_role),
                    (self.truth.sensor_slot(), sensor_role),
                ],
                polar_runway: polar_runway.as_ref(),
            },
            mask,
        )?;
        if stamps.sensor.is_some() {
            self.sensor_frames = self.sensor_frames.wrapping_add(1);
            self.last_sensor_stamp = stamps.sensor;
        }
        Ok(window)
    }

    /// Which parts of the ownship the window sees through the pilot's eye or from outside.
    pub(super) fn window_role(&self, input: &MapFrameInput<'_>) -> SlotCameraRole {
        self.window_role_in(
            input.supervisor.viewport_mode(),
            input.show_cockpit_interior,
        )
    }

    /// The same in `mode`, with the flight deck shown around the seat or not.
    pub(super) fn window_role_in(
        &self,
        mode: OperatorViewportMode,
        show_cockpit_interior: bool,
    ) -> SlotCameraRole {
        aircraft::window_camera_role_for(
            mode,
            self.ownship_visual,
            show_cockpit_interior,
            self.has_flight_deck(),
        )
    }

    /// Whether the package of the ownship describes a flight deck: controls to work, or
    /// screens for avionics to draw on.
    fn has_flight_deck(&self) -> bool {
        let asset = self.truth.active_ownship_asset();
        !self.cockpit_3d_prim_paths.is_empty()
            || asset.is_some_and(|asset| asset.live_screens().next().is_some())
    }

    fn sync_cockpit_3d_poses(&mut self) -> Result<bool, AppSimError> {
        if self.cockpit_3d_revision == self.cockpit_3d_drawn_revision {
            return Ok(false);
        }
        if self.cockpit_3d_prim_paths.is_empty() {
            self.truth.clear_ownship_cockpit_poses()?;
        } else {
            self.truth.set_ownship_cockpit_poses(
                &self.cockpit_3d_prim_paths,
                &self.cockpit_3d_transforms,
            )?;
        }
        self.cockpit_3d_drawn_revision = self.cockpit_3d_revision;
        Ok(true)
    }
}
