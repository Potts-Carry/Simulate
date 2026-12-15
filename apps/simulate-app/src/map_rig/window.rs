//! Submission of the primary scenery eye and independent optical views.

use std::time::Duration;

use sim_maplibre::{CockpitDeviceTier, TruthSceneFrame, TruthSlotMask, ViewSlotMask};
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

impl MapLibreRig {
    fn window_mask(&mut self, input: &MapFrameInput<'_>) -> Result<TruthSlotMask, AppSimError> {
        self.truth_shown = input.supervisor.viewport_mode() != OperatorViewportMode::ChartMap;
        let size = crate::app::surface_scale::fit_scenery(self.otw_px(), input.scenery_pixels);
        let resize = size != self.truth.otw_size();
        // A new baseline (e.g. the normal 30 Hz cap) forces a fresh image.
        // Adaptive rung changes already wait for a scheduled fresh draw.
        let reset = resize || input.reset_scenery_history;
        let otw = self.truth_shown && (reset || !self.retain_window(input));
        if otw && reset {
            if resize {
                let [w, h] = size;
                self.truth.resize_otw(w, h)?;
            }
            self.invalidate_window_history();
        }
        Ok(TruthSlotMask {
            otw,
            sensor: !input.sensor_exposures.is_empty()
                && self.tier.tier != CockpitDeviceTier::Handheld,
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
        let mask = self.window_mask(input)?;
        let window = self.truth_shown.then(|| WindowFrame {
            fresh: mask.otw,
            size: self.truth.otw_size(),
        });
        if !mask.otw && !mask.sensor && input.extra_camera_slots.is_empty() {
            return Ok(window);
        }
        let undulation_m = self.undulation_at(input.vehicle.position_ecef);
        let (cam_body, cam_spec) = input
            .supervisor
            .active_virtual_camera_on_body(input.profile);
        let otw_stamp = mask
            .otw
            .then(|| {
                stamps::build_camera_stamp(
                    input.timestamp,
                    &input.otw_camera,
                    self.truth.otw_size(),
                    undulation_m,
                )
            })
            .transpose()?;
        let sensor_stamp = exposure
            .filter(|_| mask.sensor)
            .map(|exp| stamps::sensor_exposure_stamp(cam_body, &cam_spec, exp, undulation_m))
            .transpose()?;
        let truth_entities = input.supervisor.truth_entities(ViewSlotMask::ALL);
        let aircraft = aircraft::scene_aircraft(
            input,
            &truth_entities,
            &mut self.truth,
            &mut self.npc_models,
            sim_dur.as_secs_f64(),
            undulation_m,
        )?;
        let sensor_role = aircraft::virtual_camera_role(&cam_spec);
        let window_role = if mode == OperatorViewportMode::SensorAperture {
            sensor_role
        } else {
            aircraft::window_camera_role(mode, self.ownship_visual, input.show_cockpit_interior)
        };
        let polar_runway = input.supervisor.active_landing_runway(input.profile);
        input.apply_runway_lighting(&mut self.truth, polar_runway.as_ref());
        self.truth.update_runway_light_profile(&self.surface.read());
        self.truth.render_frame_slots(
            TruthSceneFrame {
                timestamp: sim_dur,
                otw_stamp,
                stereo_right_stamp: None,
                sensor_stamp,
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
        if sensor_stamp.is_some() {
            self.sensor_frames = self.sensor_frames.wrapping_add(1);
            self.last_sensor_stamp = sensor_stamp;
        }
        Ok(window)
    }
}
