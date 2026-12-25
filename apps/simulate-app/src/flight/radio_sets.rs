//! The sets aboard that learn about the world by radio alone, read by the flight's own
//! clock.
//!
//! They are fed from the optical sensor exposures, whose instants and states do not
//! depend on the display's frame rate, so a flight reads the same however its frames fall.

use std::sync::Arc;

use glam::DVec3;
use sim_core::{SensorExposureEvent, SimInstant, VehicleState};
use sim_geo::{BodyEllipsoid, LocalFrame, ecef_to_geodetic};
use sim_navaids::{Listener, RunwayInUse};
use sim_radar::{AltimeterSpec, OwnMotion, RadarError, RadarPlatform, RadioAltimeter};
use sim_rf::{RfScene, SceneryTerrain};
use sim_spacetime::SimEpoch;
use sim_weather::WeatherWorld;

use super::Flight;
use super::passive::PassiveMonitor;
use super::position_fix::{Fallback, PositionFix};
use super::transmitters::Transmitters;
use super::weather_radar::StormRadars;
use crate::error::AppSimError;
use crate::host_guidance::radio::Ether;
use crate::vehicles::FreeFlightVehicle;
use crate::weather_rig::WeatherRig;
use crate::world_surface::WorldSurfaceHandle;

#[cfg(test)]
mod tests;

/// Fixes the radio altimeter's noise, so every run of a flight repeats it.
const ALTIMETER_SEED: u64 = 0x5241_4C54;
/// Height of the WP-3D's empty centre of gravity over its main wheels, metres: 140.0 and
/// 22.1 inches of `vehicles/wp3d/fdm/wp3d.xml`. The altimeter's antennas are taken to hang
/// at the centre of gravity, since no source places them.
const WP3D_CG_OVER_WHEELS_M: f64 = (140.0 - 22.1) * 0.0254;

/// The radio sets one aircraft carries. A clone is their snapshot.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct RadioSets {
    /// Storm radars, on types that carry them.
    pub(super) storm: Option<StormRadars>,
    /// The radio altimeter, on types whose panel has one.
    pub(super) altimeter: Option<RadioAltimeter>,
    /// The satellite receiver whose fixes the displays show, in an aircraft over the Earth.
    pub(super) position: Option<PositionFix>,
    /// The passive RF monitor listening for interfering transmitters.
    pub(super) passive: Option<PassiveMonitor>,
}

/// The world the antennas look into.
pub(super) struct Around<'a> {
    weather: &'a WeatherRig,
    air: Arc<WeatherWorld>,
    surface: &'a WorldSurfaceHandle,
    transmitters: &'a Transmitters,
}

impl<'a> Around<'a> {
    pub(super) fn new(
        weather: &'a WeatherRig,
        surface: &'a WorldSurfaceHandle,
        transmitters: &'a Transmitters,
    ) -> Self {
        Self {
            weather,
            air: weather.shared().world(),
            surface,
            transmitters,
        }
    }

    /// Takes every reading of `sets` due at `exposures`.
    pub(super) fn listen(
        &self,
        sets: &mut RadioSets,
        exposures: &[SensorExposureEvent],
        epoch: &SimEpoch,
    ) -> Result<(), AppSimError> {
        for exposure in exposures {
            let platform = platform(exposure.exposure_at, &exposure.state);
            let utc = epoch.utc_at(platform.at)?;
            self.seen(platform.at, epoch, |scene| -> Result<(), RadarError> {
                if let Some(position) = sets.position.as_mut() {
                    // The satellites go on while the hour of the weather is held.
                    position.advance(&platform, &exposure.state, RfScene { utc, ..scene })?;
                }
                if let Some(passive) = sets.passive.as_mut() {
                    passive.advance(&platform, RfScene { utc, ..scene })?;
                }
                if let Some(radars) = sets.storm.as_mut() {
                    radars.lower_fuselage.advance(&platform, scene)?;
                    radars
                        .tail
                        .advance(&platform, &own(&platform, scene)?, scene)?;
                }
                sets.altimeter
                    .as_mut()
                    .map_or(Ok(()), |set| set.advance(&platform, scene))
            })?;
        }
        Ok(())
    }

    /// What `look` makes of the world as it stands at the instant `at`.
    pub(super) fn seen<T, E>(
        &self,
        at: SimInstant,
        epoch: &SimEpoch,
        look: impl FnOnce(RfScene<'_>) -> Result<T, E>,
    ) -> Result<T, AppSimError>
    where
        AppSimError: From<E>,
    {
        let utc = self.weather.effective_utc(epoch.utc_at(at)?);
        let surface = self.surface.read();
        Ok(look(RfScene {
            air: self.air.as_ref(),
            surface: &SceneryTerrain(&*surface),
            emitters: self.transmitters.on_air(at),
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

pub(super) fn platform(at: SimInstant, state: &VehicleState) -> RadarPlatform {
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
    /// Height the radio altimeter tracks, metres over the ground it hears, or `None` where
    /// it hears none or the type carries no such set.
    #[must_use]
    pub(super) fn radio_height_m(&self) -> Option<f64> {
        self.radio.altimeter.as_ref()?.height_m()
    }

    /// The antennas of the aircraft as it stands at `state`. `runway` is the end the tower is
    /// landing aircraft on.
    pub(super) fn listener(&self, state: &VehicleState, runway: Option<RunwayInUse>) -> Listener {
        let here = platform(self.now(), state);
        let (lat, lon) = (here.position.lat_rad, here.position.lon_rad);
        Listener {
            at: here.at,
            position: here.position,
            velocity_ecef_m_s: state.velocity_ecef,
            geoid_m: self.world_surface().geoid_undulation_m(lat, lon),
            heading_rad: here.heading_rad,
            pitch_rad: here.pitch_rad,
            roll_rad: here.roll_rad,
            runway,
        }
    }

    /// Lets receivers listen from the aircraft as it stands at `state`. `runway` is the end
    /// the tower is landing aircraft on.
    pub(crate) fn hear<T, E>(
        &self,
        state: &VehicleState,
        runway: Option<RunwayInUse>,
        hear: impl FnOnce(Ether<'_>) -> Result<T, E>,
    ) -> Result<T, AppSimError>
    where
        AppSimError: From<E>,
    {
        let listener = self.listener(state, runway);
        let sensed = self.onboard_sensors();
        let pressure_pa = (sensed.air_data.as_ref()).and_then(|air| air.value.static_pressure_pa);
        let pressure_altitude_m = pressure_pa.and_then(sim_indicate::pressure_altitude_m);
        let around = Around::new(&self.weather, self.world_surface(), &self.transmitters);
        around.seen(listener.at, self.sim_epoch(), |scene| {
            hear(Ether {
                listener,
                scene,
                pressure_altitude_m,
            })
        })
    }

    /// Fits a new flight's aircraft with the sets its type carries.
    pub(super) fn fit_radio_sets(&mut self) -> Result<(), AppSimError> {
        let orion = self.free_vehicle() == Some(FreeFlightVehicle::JsbsimWp3d);
        self.fit_storm_radars(orion)?;
        self.radio.altimeter = orion
            .then(|| {
                let spec = AltimeterSpec::pulsed_a4(WP3D_CG_OVER_WHEELS_M);
                RadioAltimeter::new(spec, ALTIMETER_SEED)
            })
            .transpose()?;
        let earth = self.world().body() == BodyEllipsoid::WGS84;
        let fallback = self.free_vehicle().filter(|_| earth).and_then(Fallback::of);
        self.radio.position = fallback.map(PositionFix::new);
        self.radio.passive = (earth && self.free_vehicle().is_some())
            .then(PassiveMonitor::new)
            .transpose()?;
        Ok(())
    }
}
