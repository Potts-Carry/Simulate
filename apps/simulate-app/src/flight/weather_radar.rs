//! The WP-3D's weather radars and the knobs on their panels.

use sim_radar::{
    RadarControls, RadarError, RadarSpec, TailControls, TailRadar, TailSpec, WeatherRadar,
};

use super::Flight;
#[cfg(not(target_arch = "wasm32"))]
use super::radio_sets::{self, Around};
use crate::error::AppSimError;
use crate::esc_menu::Step;
use crate::esc_menu::view::RadarKnob;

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

impl Flight {
    /// The aircraft's storm radars, on a type that carries them.
    #[must_use]
    pub fn storm_radars(&self) -> Option<&StormRadars> {
        self.radio.storm.as_ref()
    }

    /// The radars' panels as they are set, on a type that carries them.
    #[must_use]
    pub fn radar_controls(&self) -> Option<StormRadarControls> {
        self.radio.storm.as_ref().map(StormRadars::controls)
    }

    /// Turns `knob` on the radars' panels one click.
    pub fn turn_radar_knob(&mut self, knob: RadarKnob, step: Step) {
        if let Some(radars) = self.radio.storm.as_mut() {
            radars.set_controls(turned(radars.controls(), knob, step));
        }
    }

    /// Paints the bearings the scanning radar has not reached yet from where the aircraft
    /// is now, for a picture that opens on a set already warm.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn fill_radar_scope(&mut self) -> Result<(), AppSimError> {
        let platform = radio_sets::platform(self.now(), &self.vehicle_state());
        if let Some(radars) = self.radio.storm.as_mut() {
            let around = Around::new(&self.weather, &self.surface, &self.transmitters);
            around.seen(platform.at, &self.epoch, |scene| {
                radars.lower_fuselage.fill_scope(&platform, scene)
            })?;
        }
        Ok(())
    }

    /// A new flight's radars, on an aircraft that has them `carried`: blank screens, their
    /// knobs where the last ones' stood.
    pub(super) fn fit_storm_radars(&mut self, carried: bool) -> Result<(), AppSimError> {
        let knobs = self.radio.storm.take().map(|radars| radars.controls());
        if carried {
            self.radio.storm = Some(StormRadars::new(knobs.unwrap_or_default())?);
        }
        Ok(())
    }
}
