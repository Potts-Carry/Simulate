//! Weather state synchronization, aircraft-locked basis, runway light geometry, and
//! per-slot GPU uniform packing for [`TruthSceneMap`].

use std::collections::BTreeMap;

use glam::{DMat3, DMat4, DVec3, Mat4};
use maplibre::headless::ViewSlotId;
use sim_core::SimInstant;
use sim_render::{RunwayLightingVisual, WeatherRenderFrame};
use sim_scenery::{
    AirportLightingController, LandingRunwayGeometry, LightingEnvironment, RunwayLightGroupLevels,
};

use super::{TruthSceneFrame, TruthSceneMap, sun_in_anchor_enu};
use crate::usd_pass::{enu_from_aircraft, ownship_in};
use crate::weather_pass::{RunwayLights, WeatherSlotFrame, emit_runway_lights};
use crate::{ConformalFrameStamp, SlotCameraRole};

impl TruthSceneMap {
    /// Updates the GPU volumetric cloud, precipitation, fog, and windshield weather state.
    pub fn set_weather(&mut self, weather: WeatherRenderFrame) {
        self.weather = weather;
    }

    /// Sets the active runway whose approach, threshold, edge, and VGSI lights render in 3D,
    /// using automatic solar/weather gating unless [`Self::set_weather_runway_lighting`] supplies
    /// explicit per-group levels (e.g. from PCL or tower overrides).
    pub fn set_weather_runway(&mut self, runway: Option<&LandingRunwayGeometry>) {
        self.weather_runway = runway.cloned();
        self.weather_runway_levels = None;
    }

    /// Sets the active runway together with explicitly commanded per-group luminous levels
    /// (from [`AirportLightingController`] PCL / tower 5-step state).
    pub fn set_weather_runway_lighting(
        &mut self,
        runway: Option<&LandingRunwayGeometry>,
        levels: RunwayLightGroupLevels,
    ) {
        self.weather_runway = runway.cloned();
        self.weather_runway_levels = Some(levels);
    }

    /// Drape fixtures on the active runway and support approach lamps above
    /// rising terrain. All views share the same versioned surface profile.
    pub fn update_runway_light_profile(
        &mut self,
        surface: &sim_scenery::AuthoritativeWorldSurface,
    ) {
        if self
            .weather_runway_levels
            .is_some_and(|levels| !levels.is_any_active())
        {
            return;
        }
        if let Some(runway) = &self.weather_runway {
            crate::weather_pass::runway_lights::LightProfile::refresh(
                &mut self.light_profile,
                runway,
                surface,
            );
        } else {
            self.light_profile = None;
        }
    }

    /// Whether `slot` shows a crew member's own view: a sensor labelled PilotEye still
    /// records the physical angles.
    fn shows_own_eye(&self, slot: ViewSlotId) -> bool {
        slot == self.otw_slot
            || Some(slot) == self.otw_right_slot
            || (slot == self.sensor_slot && !self.is_optical(slot))
    }

    pub(super) fn slot_weather_frame(
        &self,
        slot: ViewSlotId,
        viewport_px: [u32; 2],
        stamp: &ConformalFrameStamp,
        frame: &TruthSceneFrame<'_>,
    ) -> WeatherSlotFrame {
        let ownship_role = frame
            .ownship_camera_roles
            .iter()
            .find(|(role_slot, _)| *role_slot == slot)
            .map_or(SlotCameraRole::External, |(_, role)| *role);
        let is_cockpit_view = matches!(
            ownship_role,
            SlotCameraRole::CockpitInterior | SlotCameraRole::PilotEye | SlotCameraRole::HudForward
        );
        let (sun_enu, raw_daylight) = sun_in_anchor_enu(stamp, self.sun_ecef);
        let eff_daylight = attenuate_daylight(raw_daylight, self.weather);
        let night_factor = (1.0 - raw_daylight).clamp(0.0, 1.0);
        let body_from_enu = ownship_body_from_enu(slot, stamp, frame);

        let mut weather = self.weather;
        let mut light_instances = RunwayLights::default();
        weather.runway_lights = RunwayLightingVisual::NONE;
        if let Some(rwy) = self.weather_runway.as_ref().or(frame.polar_runway) {
            let levels = self.weather_runway_levels.unwrap_or_else(|| {
                let env = default_lighting_env(sun_enu, rwy, weather);
                AirportLightingController::default().evaluate(SimInstant::START, rwy, &env)
            });
            let sim_time_s = frame.timestamp.as_secs_f64();
            if let Some((lights, midpoint)) = emit_runway_lights(
                stamp,
                rwy,
                levels,
                sim_time_s,
                f64::from(night_factor),
                self.light_profile.as_ref(),
            ) {
                let ambient_glow = levels.max_surface_intensity();
                if !lights.instances.is_empty() {
                    weather.runway_lights = RunwayLightingVisual {
                        groups: levels,
                        midpoint_enu_m: midpoint,
                        ambient_glow,
                    };
                    light_instances = lights;
                    if is_cockpit_view && self.shows_own_eye(slot) {
                        let [_, _, _, cues] = &mut light_instances.axis;
                        *cues = 1.0;
                    }
                }
            }
        }
        // With HDR clouds, the light pass samples the actual column. Only
        // attenuate the remaining beam by surface haze, even when the local
        // weather sample places the aircraft inside a broken layer. Leave
        // automatic light selection and the sensor's standalone pass alone.
        let sigma = self.atmosphere_weather.fog_extinction_per_m;
        if !light_instances.instances.is_empty()
            && self.atmosphere_enabled
            && !self.is_optical(slot)
            && sigma > 0.0
        {
            weather.visibility_m = 3.912 / sigma;
        }
        WeatherSlotFrame::build(
            stamp,
            sun_enu,
            eff_daylight,
            night_factor,
            weather,
            is_cockpit_view,
            body_from_enu,
            [viewport_px[0] as f32, viewport_px[1] as f32],
            light_instances,
        )
    }

    pub(super) fn publish_weather_draws(&self, draws: BTreeMap<ViewSlotId, WeatherSlotFrame>) {
        if let Ok(mut shared) = self.weather_draws.try_borrow_mut() {
            *shared = draws;
        }
    }
}

fn default_lighting_env(
    sun_enu: DVec3,
    rwy: &LandingRunwayGeometry,
    weather: WeatherRenderFrame,
) -> LightingEnvironment {
    let sun_elevation_deg = sun_enu.z.clamp(-1.0, 1.0).asin().to_degrees();
    let field_msl = rwy.field_elevation_msl_m as f32;
    let ceiling_agl_m = weather
        .clouds
        .iter()
        .take(weather.cloud_count.min(4) as usize)
        .filter(|layer| layer.coverage >= 0.55)
        .map(|layer| (layer.base_m - field_msl).max(0.0))
        .reduce(f32::min);
    LightingEnvironment {
        sun_elevation_deg,
        visibility_m: weather.visibility_m,
        ceiling_agl_m,
        in_cloud_fraction: weather.in_cloud_fraction,
    }
}

fn ownship_body_from_enu(
    slot: ViewSlotId,
    stamp: &ConformalFrameStamp,
    frame: &TruthSceneFrame<'_>,
) -> Mat4 {
    let Some(ownship) = ownship_in(frame.aircraft, slot) else {
        return Mat4::IDENTITY;
    };
    let Some(enu_from_body) = enu_from_aircraft(stamp, &ownship.placement) else {
        return Mat4::IDENTITY;
    };
    let enu_rot = DMat3::from_cols(
        enu_from_body.x_axis.truncate(),
        enu_from_body.y_axis.truncate(),
        enu_from_body.z_axis.truncate(),
    );
    DMat4::from_mat3(enu_rot.transpose()).as_mat4()
}

pub(super) fn attenuate_daylight(daylight: f32, weather: WeatherRenderFrame) -> f32 {
    if weather.is_clear() {
        return daylight;
    }
    let overcast = 1.0 - 0.55 * weather.overcast_ambient_dim.clamp(0.0, 1.0);
    (daylight * overcast + 0.45 * weather.lightning_flash.clamp(0.0, 1.0)).clamp(0.0, 1.5)
}
