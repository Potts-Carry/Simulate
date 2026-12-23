//! The WP-3D's lower-fuselage weather radar, turned by the flight's own clock.
//!
//! It is fed from the optical sensor exposures, whose instants and states do not
//! depend on the display's frame rate, so a flight paints the same radials however
//! its frames fall.

use std::sync::Arc;

use glam::DVec3;
use sim_core::{SensorExposureEvent, SimInstant, VehicleState};
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim_radar::{
    RadarControls, RadarPlatform, RadarScene, RadarSpec, SceneryTerrain, WeatherRadar,
};
use sim_spacetime::SimEpoch;
use sim_weather::WeatherWorld;

use super::Flight;
use crate::error::AppSimError;
use crate::esc_menu::Step;
use crate::esc_menu::view::RadarKnob;
use crate::vehicles::FreeFlightVehicle;
use crate::weather_rig::WeatherRig;
use crate::world_surface::WorldSurfaceHandle;

#[cfg(test)]
mod tests;

/// Fixes the receiver noise, so every run of a flight repeats it.
const NOISE_SEED: u64 = 0x5750_3344;
/// Range settings of the scope, nautical miles.
const RANGES_NM: [f64; 5] = [10.0, 20.0, 40.0, 80.0, 160.0];
const TILT_STEP_DEG: f64 = 1.0;
const GAIN_STEP_DB: f64 = 5.0;

/// The world the antenna looks into.
pub(super) struct Around<'a> {
    weather: &'a WeatherRig,
    air: Arc<WeatherWorld>,
    surface: &'a WorldSurfaceHandle,
}

impl<'a> Around<'a> {
    pub(super) fn new(weather: &'a WeatherRig, surface: &'a WorldSurfaceHandle) -> Self {
        Self {
            weather,
            air: weather.shared().world(),
            surface,
        }
    }

    /// Paints the radials swept up to each of `exposures`.
    pub(super) fn sweep(
        &self,
        radar: &mut WeatherRadar,
        exposures: &[SensorExposureEvent],
        epoch: &SimEpoch,
    ) -> Result<(), AppSimError> {
        for exposure in exposures {
            let platform = platform(exposure.exposure_at, &exposure.state);
            self.seen(&platform, epoch, |scene| radar.advance(&platform, scene))?;
        }
        Ok(())
    }

    fn seen(
        &self,
        platform: &RadarPlatform,
        epoch: &SimEpoch,
        paint: impl FnOnce(RadarScene<'_>) -> Result<u32, sim_radar::RadarError>,
    ) -> Result<u32, AppSimError> {
        let utc = self.weather.effective_utc(epoch.utc_at(platform.at)?);
        let surface = self.surface.read();
        Ok(paint(RadarScene {
            air: self.air.as_ref(),
            surface: &SceneryTerrain(&*surface),
            utc,
        })?)
    }
}

fn platform(at: SimInstant, state: &VehicleState) -> RadarPlatform {
    let position = ecef_to_geodetic(state.position_ecef);
    let frame = LocalFrame::at(&position);
    let ned = |body: DVec3| frame.ecef_to_ned_vector(state.attitude * body);
    let (nose, right, down) = (ned(DVec3::X), ned(DVec3::Y), ned(DVec3::Z));
    RadarPlatform {
        at,
        position,
        velocity_ned_m_s: frame.ecef_to_ned_vector(state.velocity_ecef),
        heading_rad: nose.y.atan2(nose.x),
        pitch_rad: (-nose.z).clamp(-1.0, 1.0).asin(),
        roll_rad: right.z.atan2(down.z),
    }
}

/// `controls` with `knob` turned one click.
fn turned(mut controls: RadarControls, knob: RadarKnob, step: Step) -> RadarControls {
    let sign = match step {
        Step::Prev => -1.0,
        Step::Next => 1.0,
    };
    match knob {
        RadarKnob::Transmit => controls.transmitting = !controls.transmitting,
        RadarKnob::Tilt => controls.tilt_deg += sign * TILT_STEP_DEG,
        RadarKnob::Gain => controls.gain_db += sign * GAIN_STEP_DB,
        RadarKnob::Range => {
            let now = controls.range_nm;
            let next = match step {
                Step::Prev => RANGES_NM.iter().rev().find(|range| **range < now),
                Step::Next => RANGES_NM.iter().find(|range| **range > now),
            };
            controls.range_nm = next.copied().unwrap_or(now);
        }
    }
    controls
}

impl Flight {
    /// The aircraft's weather radar, on a type that carries one.
    #[must_use]
    pub fn weather_radar(&self) -> Option<&WeatherRadar> {
        self.radar.as_ref()
    }

    /// The radar's panel as it is set, on a type that carries one.
    #[must_use]
    pub fn radar_controls(&self) -> Option<RadarControls> {
        self.radar.as_ref().map(WeatherRadar::controls)
    }

    /// Turns `knob` on the radar's panel one click.
    pub fn turn_radar_knob(&mut self, knob: RadarKnob, step: Step) {
        if let Some(radar) = self.radar.as_mut() {
            radar.set_controls(turned(radar.controls(), knob, step));
        }
    }

    /// Paints the bearings the antenna has not reached yet from where the aircraft is
    /// now, for a picture that opens on a set already warm.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn fill_radar_scope(&mut self) -> Result<(), AppSimError> {
        let platform = platform(self.now(), &self.vehicle_state());
        if let Some(radar) = self.radar.as_mut() {
            Around::new(&self.weather, &self.surface).seen(&platform, &self.epoch, |scene| {
                radar.fill_scope(&platform, scene)
            })?;
        }
        Ok(())
    }

    /// A new flight's radar: a blank scope, its knobs where the last one's stood.
    pub(super) fn fit_weather_radar(&mut self) -> Result<(), AppSimError> {
        let carried = self.free_vehicle() == Some(FreeFlightVehicle::JsbsimWp3d);
        let knobs = self.radar.take().map(|radar| radar.controls());
        if carried {
            let mut radar = WeatherRadar::new(RadarSpec::wp3d_lower_fuselage(), NOISE_SEED)?;
            radar.set_controls(knobs.unwrap_or_default());
            self.radar = Some(radar);
        }
        Ok(())
    }
}
