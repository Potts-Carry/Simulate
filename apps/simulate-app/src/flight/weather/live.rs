//! Opt-in station weather follows the aircraft, independently of camera motion.

use sim_geo::ecef_to_geodetic;

use super::Flight;

impl Flight {
    /// Starts or cancels station updates, restoring the last local weather on cancel.
    pub(crate) fn toggle_live_weather(&mut self) -> bool {
        self.weather.toggle_live()
    }

    /// Polls the host clock even when the Weather tab has paused simulation time.
    pub(crate) fn poll_live_weather(&mut self) {
        if self.weather.live_enabled() && self.world().body() == sim_geo::BodyEllipsoid::WGS84 {
            let pos = ecef_to_geodetic(self.display_vehicle_state().position_ecef);
            self.weather
                .poll_live(&pos, crate::sky_rig::wall_clock_utc_s() as i64);
        }
    }
}

#[cfg(test)]
impl Flight {
    /// Loads the cloudy station response for the offline flight audit.
    pub(crate) fn use_test_observation(&mut self) {
        let pos = ecef_to_geodetic(self.display_vehicle_state().position_ecef);
        self.weather.use_test_observation(&pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::TruthSky;
    use crate::error::AppSimError;
    use crate::sky_rig::SkyRig;
    use crate::weather_rig::{StartupSpawnOverride, StartupWeatherConfig};
    use sim_geo::Geodetic;

    #[test]
    fn live_decks_wind_and_qnh_reach_sky_sea_and_instruments() -> Result<(), AppSimError> {
        let mut flight = Flight::new()?;
        flight.apply_startup_weather(&StartupWeatherConfig {
            spawn: Some(StartupSpawnOverride::Airborne {
                spawn: Geodetic::from_degrees(39.13, -75.47, 500.0),
                heading_rad: 0.0,
                field_elev_m: 6.0,
            }),
            ..StartupWeatherConfig::default()
        })?;
        flight.use_test_observation();
        let qnh = flight.sync_baro_qnh();
        let status = flight.weather_status();
        assert!((qnh - 997.6).abs() < 0.1);
        assert!((qnh - status.altimeter_hpa).abs() < 0.1);
        assert!((qnh - status.qnh_hpa).abs() < 0.1);
        let mut rig = SkyRig::new();
        let sky = rig.evaluate_for_view(
            &flight,
            flight.display_vehicle_state().position_ecef,
            0.0,
            false,
        );
        let truth = TruthSky::of(&sky);
        assert_eq!(truth.weather.cloud_count, 2);
        assert!((truth.water_weather.wind_speed_m_s - 9.26).abs() < 0.05);
        assert!((truth.water_weather.wind_from_deg - 220.0).abs() < 0.05);
        assert!(truth.water_weather.cloud_cover >= 0.8);
        assert!(sky.atmosphere.cirrus_cover > 0.0);
        Ok(())
    }
}
