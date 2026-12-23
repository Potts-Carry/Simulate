//! The steady air round the aircraft and its place in a cyclone, for the storm pilot and the
//! mission film.

use glam::DVec3;
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim_weather::WeatherPhenomenon;

use super::Flight;

/// Air around the aircraft without its turbulent gusts, for guidance and mission logs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SteadyAir {
    /// Speed through the steady air, m/s.
    pub true_airspeed_m_s: f64,
    /// Air density, kg/m^3.
    pub density_kg_m3: f64,
    /// Static pressure, Pa.
    pub pressure_pa: f64,
    /// Mean wind, metres per second towards north, east and down.
    pub wind_ned_m_s: DVec3,
    /// Precipitation rate, mm/h.
    pub rain_mm_h: f64,
    /// Turbulence strength as a cube-root eddy dissipation rate, m^(2/3)/s.
    pub turbulence_edr: f64,
}

impl SteadyAir {
    /// Airspeed that gives the same dynamic pressure at standard sea-level density, m/s.
    #[must_use]
    pub fn equivalent_airspeed_m_s(&self) -> f64 {
        self.true_airspeed_m_s * (self.density_kg_m3 / 1.225).max(0.0).sqrt()
    }
}

impl Flight {
    /// Offset of the aircraft from the nearest moving cyclone centre, metres north and east.
    #[must_use]
    pub fn cyclone_offset_ne_m(&self) -> Option<(f64, f64)> {
        let pos = ecef_to_geodetic(self.vehicle_state().position_ecef);
        let utc = self.weather.effective_utc(self.current_utc_or_epoch());
        let world = self.weather.shared().world();
        world
            .phenomena
            .iter()
            .filter_map(|feature| match feature {
                WeatherPhenomenon::TropicalCyclone(tc) => Some(tc.offset_ne_m(&pos, utc)),
                _ => None,
            })
            .min_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)))
    }

    /// Air around the aircraft without its turbulent gusts.
    #[must_use]
    pub fn steady_air(&self) -> SteadyAir {
        let state = self.vehicle_state();
        let pos = ecef_to_geodetic(state.position_ecef);
        let utc = self.weather.effective_utc(self.current_utc_or_epoch());
        let sample = self.sample_weather_at(&pos, utc);
        let wind_ecef = LocalFrame::at(&pos).ned_to_ecef() * sample.wind_ned_m_s;
        SteadyAir {
            true_airspeed_m_s: (state.velocity_ecef - wind_ecef).length(),
            density_kg_m3: sample.density_kg_m3,
            pressure_pa: sample.pressure_pa,
            wind_ned_m_s: sample.wind_ned_m_s,
            rain_mm_h: sample.weather.precip_rate_mm_h,
            turbulence_edr: sample.weather.turbulence_edr,
        }
    }
}
