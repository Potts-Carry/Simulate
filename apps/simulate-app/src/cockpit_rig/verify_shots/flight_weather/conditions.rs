//! Weather for the views that set their own instead of taking a preset.

use super::View;

impl View {
    pub(super) fn custom_weather(&self) -> sim_weather::CustomWeatherParams {
        let mut weather = sim_weather::CustomWeatherParams {
            wind_speed_kt: 12.0,
            wind_dir_deg: 135.0,
            cloud_coverage: 0.15,
            visibility_m: 68_000.0,
            ..sim_weather::CustomWeatherParams::default()
        };
        match self.name {
            _ if self.is_flank() => {
                // Hold the same fair-weather column across both quality tiers.
                weather.cloud_coverage = 0.35;
                weather.cloud_base_ft = 1_100.0 / 0.3048;
                weather.cloud_thickness_ft = 1_700.0 / 0.3048;
                weather.wind_speed_kt = 8.0;
                weather.wind_dir_deg = 240.0;
            }
            "surf" | "swell" => weather.wind_speed_kt = 26.0,
            "spray" => weather.wind_speed_kt = 46.0,
            "spindrift" | "rollers" => {
                weather.wind_speed_kt = 31.0;
                weather.wind_dir_deg = 326.0;
            }
            "lake-rain" | "lake-calm" | "glass" | "mirror-bay" => {
                weather.wind_speed_kt = 2.5;
                weather.cloud_coverage = 0.48;
                if self.name == "lake-rain" {
                    weather.precip_rate_mm_h = 9.0;
                    weather.precip_kind = sim_atmosphere::PrecipitationKind::Rain;
                }
            }
            "cloud-mirror" => {
                weather.wind_speed_kt = 3.0;
                weather.cloud_coverage = 0.33;
            }
            "lagoon-pass" | "island-sunset" => {
                weather.cloud_coverage = 0.22;
                weather.wind_speed_kt = 7.0;
            }
            "congestus" => {
                // Heaped summer cumulus seen from an airliner climbing past the tops.
                weather.cloud_coverage = 0.46;
                weather.cloud_base_ft = 1_300.0 / 0.3048;
                weather.cloud_thickness_ft = 2_900.0 / 0.3048;
                weather.wind_speed_kt = 6.0;
                // The humid air that feeds such clouds is never desert-clear.
                weather.visibility_m = 30_000.0;
            }
            "arete" => {
                weather.cloud_coverage = 0.43;
                weather.cloud_base_ft = 6_900.0;
                weather.cloud_thickness_ft = 4_200.0;
            }
            _ => {}
        }
        weather
    }
}
