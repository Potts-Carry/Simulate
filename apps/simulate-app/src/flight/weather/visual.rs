//! Resolve flight weather once for the sky, projected shadows and the water spectrum.

use glam::DVec3;
use sim_atmosphere::{
    CloudKind, PrecipitationKind, WeatherConditions, WeatherPreset, WeatherState,
};
use sim_geo::{Geodetic, ecef_to_geodetic};
use sim_render::WeatherRenderFrame;
use sim_weather::visibility_from_hydrometeors_m;

use super::Flight;

/// Visibility for the haze over the whole ground, from the weather at the surface.
///
/// An observer above a storm is out of its rain. The clouds draw that rain below, and
/// spreading it out to the horizon would hide the clear country around the storm.
fn haze_visibility_m(surface: &WeatherState, rain_at_eye_mm_h: f64) -> f64 {
    let rain = surface.precip_rate_mm_h;
    if rain_at_eye_mm_h >= rain || surface.precip_kind == PrecipitationKind::Dust {
        return surface.visibility_m;
    }
    let aerosol = surface.aerosol_optical_depth;
    let through = |rate| visibility_from_hydrometeors_m(0.0, surface.precip_kind, rate, aerosol);
    // Fog or a reported visibility below that of the rain stays what it is.
    if surface.visibility_m < 0.98 * through(rain) {
        surface.visibility_m
    } else {
        through(rain_at_eye_mm_h)
    }
}

impl Flight {
    /// The Weather tab or a startup scenario has taken control of the visual presets.
    pub(crate) fn weather_selected(&self) -> bool {
        self.weather.selected
    }

    /// Camera-relative airflow includes airspeed. The sea state must instead use the
    /// near-surface wind from the same field and effective UTC as the flight model.
    pub(crate) fn visual_conditions(
        &self,
        observer: DVec3,
        frame: &WeatherRenderFrame,
        mut visual: WeatherConditions,
    ) -> WeatherConditions {
        if !self.weather_selected() {
            return visual;
        }
        let surface = Geodetic {
            height_m: 10.0,
            ..ecef_to_geodetic(observer)
        };
        let utc = self.weather.effective_utc(self.current_utc_or_epoch());
        let air = self.sample_weather_at(&surface, utc);
        let wind = air.wind_ned_m_s;
        visual.wind_speed_m_s = wind.x.hypot(wind.y) as f32;
        visual.wind_from_deg = (-wind.y).atan2(-wind.x).to_degrees() as f32;
        visual.gust_m_s = air.weather.gust_ned_m_s.truncate().length() as f32;
        // In-cloud extinction is integrated along the ray. Using the air sample at
        // aircraft altitude here would paint an IMC veil over gaps between clouds.
        let rain_at_eye = f64::from(frame.precip_rate_mm_h);
        visual.visibility_m = haze_visibility_m(&air.weather, rain_at_eye) as f32;
        visual.haze_density = (air.weather.aerosol_optical_depth as f32 * 1.6).clamp(0.02, 1.0);
        visual.precipitation = (frame.precip_rate_mm_h / 18.0).sqrt();
        visual.precip_is_snow = frame.precip_kind == 3;
        visual.lightning_intensity = frame.lightning_flash;
        visual.cloud_cover = 0.0;
        visual.cirrus_cover = 0.0;
        visual.preset = WeatherPreset::Clear;
        for deck in frame.clouds.iter().take(frame.cloud_count as usize) {
            if deck.kind == 3 {
                visual.cirrus_cover = visual.cirrus_cover.max(deck.coverage);
            } else if deck.coverage > visual.cloud_cover {
                visual.cloud_cover = deck.coverage;
                visual.cloud_base_m = deck.base_m;
                visual.cloud_top_m = deck.top_m;
                visual.cloud_kind = match deck.kind {
                    0 => CloudKind::Stratiform,
                    2 => CloudKind::Convective,
                    _ => CloudKind::Cumuliform,
                };
                visual.preset = match deck.kind {
                    0 => WeatherPreset::Overcast,
                    2 => WeatherPreset::Storm,
                    _ if deck.coverage >= 0.65 => WeatherPreset::Broken,
                    _ if deck.coverage >= 0.45 => WeatherPreset::Scattered,
                    _ => WeatherPreset::FairCumulus,
                };
            }
        }
        visual.sanitized()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface(rain_mm_h: f64, reported_m: f64) -> WeatherState {
        let rain = visibility_from_hydrometeors_m(0.0, PrecipitationKind::Rain, rain_mm_h, 0.1);
        WeatherState {
            precip_kind: PrecipitationKind::Rain,
            precip_rate_mm_h: rain_mm_h,
            aerosol_optical_depth: 0.1,
            visibility_m: rain.min(reported_m),
            ..WeatherState::CLEAR
        }
    }

    #[test]
    fn rain_below_an_observer_does_not_dim_the_whole_country() {
        let storm = surface(50.0, 100_000.0);
        assert!(storm.visibility_m < 6_000.0);
        assert_eq!(haze_visibility_m(&storm, 50.0), storm.visibility_m);
        let above = haze_visibility_m(&storm, 0.0);
        assert!(above > 8.0 * storm.visibility_m, "{above}");
        // It clears step by step through the top of the cloud.
        let between = haze_visibility_m(&storm, 5.0);
        assert!(storm.visibility_m < between && between < above);
    }

    #[test]
    fn fog_and_dust_stay_when_the_rain_is_out_of_the_way() {
        let fog = surface(5.0, 800.0);
        assert_eq!(haze_visibility_m(&fog, 0.0), 800.0);
        let dust = WeatherState {
            precip_kind: PrecipitationKind::Dust,
            ..surface(5.0, 100_000.0)
        };
        assert_eq!(haze_visibility_m(&dust, 0.0), dust.visibility_m);
    }
}
