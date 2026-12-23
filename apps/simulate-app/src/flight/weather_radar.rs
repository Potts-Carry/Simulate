//! The WP-3D's weather radars, turned by the flight's own clock.
//!
//! They are fed from the optical sensor exposures, whose instants and states do not
//! depend on the display's frame rate, so a flight paints the same rays however its
//! frames fall.

use std::sync::Arc;

use glam::DVec3;
use sim_core::{SensorExposureEvent, SimInstant, VehicleState};
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim_radar::{
    OwnMotion, RadarControls, RadarError, RadarPlatform, RadarSpec, TailControls, TailRadar,
    TailSpec, WeatherRadar,
};
use sim_rf::{RfScene, SceneryTerrain};
use sim_spacetime::SimEpoch;
use sim_weather::WeatherWorld;

use super::Flight;
use crate::error::AppSimError;
use crate::esc_menu::Step;
use crate::esc_menu::view::RadarKnob;
use crate::vehicles::FreeFlightVehicle;
use crate::weather_rig::WeatherRig;
use crate::world_surface::WorldSurfaceHandle;

mod knobs;
#[cfg(test)]
mod tests;

use knobs::turned;

/// Fixes the receiver noise, so every run of a flight repeats it.
const NOISE_SEED: u64 = 0x5750_3344;
/// Tells the tail set's noise from the scope's.
const TAIL_NOISE_SALT: u64 = 0x5444_5221;

/// The storm radars one aircraft carries. A clone is their snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct StormRadars {
    /// The scanning radar under the fuselage.
    pub lower_fuselage: WeatherRadar,
    /// The Doppler radar in the tail.
    pub tail: TailRadar,
}

/// The panels of an aircraft's [`StormRadars`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StormRadarControls {
    /// The scanning radar's.
    pub lower_fuselage: RadarControls,
    /// The tail radar's.
    pub tail: TailControls,
}

impl StormRadars {
    fn new(controls: StormRadarControls) -> Result<Self, RadarError> {
        let mut radars = Self {
            lower_fuselage: WeatherRadar::new(RadarSpec::wp3d_lower_fuselage(), NOISE_SEED)?,
            tail: TailRadar::new(TailSpec::wp3d_tail(), NOISE_SEED ^ TAIL_NOISE_SALT)?,
        };
        radars.set_controls(controls);
        Ok(radars)
    }

    fn controls(&self) -> StormRadarControls {
        StormRadarControls {
            lower_fuselage: self.lower_fuselage.controls(),
            tail: self.tail.controls(),
        }
    }

    fn set_controls(&mut self, controls: StormRadarControls) {
        self.lower_fuselage.set_controls(controls.lower_fuselage);
        self.tail.set_controls(controls.tail);
    }
}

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

    /// Paints the rays swept up to each of `exposures`.
    pub(super) fn sweep(
        &self,
        radars: &mut StormRadars,
        exposures: &[SensorExposureEvent],
        epoch: &SimEpoch,
    ) -> Result<(), AppSimError> {
        for exposure in exposures {
            let platform = platform(exposure.exposure_at, &exposure.state);
            self.seen(&platform, epoch, |scene| {
                radars.lower_fuselage.advance(&platform, scene)?;
                radars
                    .tail
                    .advance(&platform, &own(&platform, scene)?, scene)
            })?;
        }
        Ok(())
    }

    fn seen(
        &self,
        platform: &RadarPlatform,
        epoch: &SimEpoch,
        paint: impl FnOnce(RfScene<'_>) -> Result<u32, RadarError>,
    ) -> Result<u32, AppSimError> {
        let utc = self.weather.effective_utc(epoch.utc_at(platform.at)?);
        let surface = self.surface.read();
        Ok(paint(RfScene {
            air: self.air.as_ref(),
            surface: &SceneryTerrain(&*surface),
            utc,
        })?)
    }
}

/// What the aircraft's instruments make of its flight. They are taken to read true.
fn own(platform: &RadarPlatform, scene: RfScene<'_>) -> Result<OwnMotion, RadarError> {
    Ok(OwnMotion {
        velocity_ned_m_s: platform.velocity_ned_m_s,
        wind_ned_m_s: scene.air_at(0.0, &platform.position)?.wind_ned_m_s,
    })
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

impl Flight {
    /// The aircraft's storm radars, on a type that carries them.
    #[must_use]
    pub fn storm_radars(&self) -> Option<&StormRadars> {
        self.radars.as_ref()
    }

    /// The radars' panels as they are set, on a type that carries them.
    #[must_use]
    pub fn radar_controls(&self) -> Option<StormRadarControls> {
        self.radars.as_ref().map(StormRadars::controls)
    }

    /// Turns `knob` on the radars' panels one click.
    pub fn turn_radar_knob(&mut self, knob: RadarKnob, step: Step) {
        if let Some(radars) = self.radars.as_mut() {
            radars.set_controls(turned(radars.controls(), knob, step));
        }
    }

    /// Paints the bearings the scanning radar has not reached yet from where the aircraft
    /// is now, for a picture that opens on a set already warm.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn fill_radar_scope(&mut self) -> Result<(), AppSimError> {
        let platform = platform(self.now(), &self.vehicle_state());
        if let Some(radars) = self.radars.as_mut() {
            Around::new(&self.weather, &self.surface).seen(&platform, &self.epoch, |scene| {
                radars.lower_fuselage.fill_scope(&platform, scene)
            })?;
        }
        Ok(())
    }

    /// A new flight's radars: blank screens, their knobs where the last ones' stood.
    pub(super) fn fit_storm_radars(&mut self) -> Result<(), AppSimError> {
        let carried = self.free_vehicle() == Some(FreeFlightVehicle::JsbsimWp3d);
        let knobs = self.radars.take().map(|radars| radars.controls());
        if carried {
            self.radars = Some(StormRadars::new(knobs.unwrap_or_default())?);
        }
        Ok(())
    }
}
