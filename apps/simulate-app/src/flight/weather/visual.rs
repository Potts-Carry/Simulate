//! Resolve flight weather once for the sky, projected shadows and the water spectrum.

use glam::DVec3;
use sim_atmosphere::{CloudKind, WeatherConditions, WeatherPreset};
use sim_geo::{Geodetic, ecef_to_geodetic};
use sim_render::WeatherRenderFrame;

use super::Flight;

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
        visual.visibility_m = air.weather.visibility_m as f32;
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
