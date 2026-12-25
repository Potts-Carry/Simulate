//! Water, slipstream, and forces on the cockpit glass of the flown aircraft.

use glam::DVec3;
use sim_atmosphere::AtmosphereSample;
use sim_core::VehicleState;
use sim_geo::{LocalFrame, ecef_to_geodetic};

use super::super::Flight;
use crate::vehicles::FreeFlightVehicle;
use crate::weather_rig::{GlassAir, WindshieldFlightInputs, compute_windshield_inputs};

impl Flight {
    /// Slipstream, vibration, and tangent forces on the glass. Only a cockpit view needs
    /// the running engine and the felt force.
    pub(super) fn glass_inputs(
        &self,
        state: &VehicleState,
        rel_air_ecef: DVec3,
        sample: &AtmosphereSample,
        is_cockpit_view: bool,
    ) -> WindshieldFlightInputs {
        let glass_cutoff_m = match self.free_vehicle() {
            Some(FreeFlightVehicle::JsbsimP38g) => 0.85,
            Some(FreeFlightVehicle::JsbsimWp3d) => 1.55,
            Some(FreeFlightVehicle::JsbsimLongitude) => 1.40,
            _ => 0.92,
        };
        let articulation = is_cockpit_view.then(|| self.articulation());
        let force = if is_cockpit_view {
            self.specific_force_frd_m_s2()
        } else {
            None
        };
        compute_windshield_inputs(
            self.windshield_equipment(),
            articulation.as_ref(),
            state.attitude,
            rel_air_ecef,
            force,
            sample.density_kg_m3,
            glass_cutoff_m,
        )
    }

    /// Feeds air data and advances glass water, wiper, and defroster after a physics step.
    pub(in crate::flight) fn step_weather_after_physics(&mut self, dt_s: f64) {
        self.weather
            .set_windshield_equipment(self.windshield_equipment());
        let state = self.vehicle_state();
        let pos = ecef_to_geodetic(state.position_ecef);
        let utc = self.weather.effective_utc(self.current_utc_or_epoch());
        let sample = self.sample_weather_at(&pos, utc);
        let wind_ecef = LocalFrame::at(&pos).ned_to_ecef()
            * (sample.wind_ned_m_s + sample.weather.gust_ned_m_s);
        let rel_air_ecef = wind_ecef - state.velocity_ecef;
        let glass = self.glass_inputs(&state, rel_air_ecef, &sample, true);
        let tas_m_s = rel_air_ecef.length();
        self.sensors.observe_air_data(sample.pressure_pa, tas_m_s);
        self.weather.step_visuals(
            dt_s,
            &sample,
            GlassAir {
                tas_m_s,
                propwash_m_s: f64::from(glass.propwash_m_s),
            },
        );
    }
}

#[cfg(test)]
mod tests;
