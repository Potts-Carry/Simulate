//! Fixed positions, solar angles and weather for repeatable flight comparisons.

use super::{View, WeatherPreset};

const LAGOON: View = View {
    name: "lagoon",
    location: [-16.571, -151.695, 4_100.0],
    heading_deg: 329.0,
    depression_deg: 28.0,
    sun_deg: [17.0, 18.0],
    weather: WeatherPreset::ClearIsa,
};

const CLOUDS: View = View {
    name: "cumulus",
    location: [46.705, 7.862, 3_400.0],
    heading_deg: 68.0,
    depression_deg: 9.0,
    sun_deg: [-38.0, 9.0],
    weather: WeatherPreset::FairWeatherCumulus,
};

const DOVER: View = View {
    name: "observed",
    location: [39.13, -75.47, 800.0],
    heading_deg: 128.0,
    depression_deg: 7.0,
    sun_deg: [55.0, 36.0],
    weather: WeatherPreset::ClearIsa,
};

/// All supported shots in capture order.
pub(super) const VIEWS: &[View] = &[
    LAGOON,
    View {
        name: "breakers",
        location: [-4.29453, 55.70058, 88.0],
        heading_deg: 213.0,
        depression_deg: 48.0,
        sun_deg: [64.0, 42.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "headland",
        location: [-4.2778, 55.7392, 135.0],
        heading_deg: 112.0,
        depression_deg: 35.0,
        sun_deg: [-52.0, 32.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "makena",
        location: [20.6321, -156.44865, 115.0],
        heading_deg: 134.0,
        depression_deg: 62.0,
        sun_deg: [69.0, 41.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "alpine",
        location: [46.7141, 7.9771, 890.0],
        heading_deg: 66.0,
        depression_deg: 25.0,
        sun_deg: [-58.0, 23.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "last-light",
        location: [46.717, 7.962, 646.0],
        heading_deg: 242.0,
        depression_deg: 5.0,
        sun_deg: [7.0, 5.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "ridge",
        location: [45.992, 7.674, 3850.0],
        heading_deg: 217.0,
        depression_deg: 6.0,
        sun_deg: [-59.0, 21.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "harbor",
        location: [37.79375, -122.3096, 120.0],
        heading_deg: 296.0,
        depression_deg: 31.0,
        sun_deg: [-47.0, 25.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "channel",
        location: [40.6693, -74.1026, 95.0],
        heading_deg: 102.0,
        depression_deg: 28.0,
        sun_deg: [75.0, 34.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "timber",
        location: [46.71765, 7.9803, 731.0],
        heading_deg: 225.0,
        depression_deg: 15.0,
        sun_deg: [24.0, 17.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "meadow",
        location: [46.6762, 7.8760, 626.0],
        heading_deg: 60.0,
        depression_deg: 14.0,
        sun_deg: [140.0, 34.0],
        weather: WeatherPreset::ClearIsa,
    },
    View {
        name: "city",
        location: [47.3850, 8.5180, 640.0],
        ..DOVER
    },
    View {
        name: "aletsch",
        location: [46.5406, 8.0278, 3880.0],
        heading_deg: 341.0,
        depression_deg: 11.0,
        sun_deg: [66.0, 28.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "cloud-mirror",
        location: [46.7184, 7.9668, 635.0],
        heading_deg: 254.0,
        depression_deg: 4.0,
        sun_deg: [15.0, 11.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "tide",
        location: [-4.29422, 55.7005, 102.0],
        heading_deg: 243.0,
        depression_deg: 48.0,
        sun_deg: [24.0, 40.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "monsoon",
        location: [-4.29453, 55.70058, 90.0],
        heading_deg: 229.0,
        depression_deg: 31.0,
        sun_deg: [34.0, 26.0],
        weather: WeatherPreset::OvercastRain,
    },
    View {
        name: "arete",
        location: [45.9852, 7.6648, 4280.0],
        heading_deg: 192.0,
        depression_deg: 13.0,
        sun_deg: [79.0, 31.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "lagoon-pass",
        location: [-16.571, -151.695, 4100.0],
        heading_deg: 329.0,
        depression_deg: 29.0,
        sun_deg: [12.0, 26.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "cloud-flight",
        location: [46.705, 7.862, 2950.0],
        heading_deg: 65.0,
        depression_deg: 11.0,
        sun_deg: [-43.0, 7.0],
        weather: WeatherPreset::FairWeatherCumulus,
    },
    View {
        name: "lake-west",
        location: [46.808, 8.067, 4590.0],
        heading_deg: 222.0,
        depression_deg: 29.0,
        sun_deg: [18.0, 17.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "coast-flight",
        location: [-4.301, 55.692, 630.0],
        heading_deg: 32.0,
        depression_deg: 21.0,
        sun_deg: [35.0, 15.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "swell",
        location: [-16.542, -151.794, 14.0],
        heading_deg: 125.0,
        depression_deg: 12.0,
        sun_deg: [17.0, 19.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "spray",
        location: [-16.577, -151.809, 40.0],
        heading_deg: 162.0,
        depression_deg: 29.0,
        sun_deg: [63.0, 37.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "gale",
        location: [-16.56, -151.82, 41.0],
        heading_deg: 207.0,
        depression_deg: 24.0,
        sun_deg: [-13.0, 31.0],
        weather: WeatherPreset::HurricaneEyewall,
    },
    View {
        name: "lake-rain",
        location: [46.7184, 7.9668, 618.0],
        heading_deg: 254.0,
        depression_deg: 11.0,
        sun_deg: [18.0, 21.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "lake-calm",
        location: [46.7184, 7.9668, 618.0],
        heading_deg: 254.0,
        depression_deg: 11.0,
        sun_deg: [18.0, 21.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "island-sunset",
        location: [-16.547, -151.752, 2590.0],
        heading_deg: 93.0,
        depression_deg: 25.0,
        sun_deg: [0.0, 4.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "spindrift",
        location: [-4.2785, 55.7409, 8.0],
        heading_deg: 90.0,
        depression_deg: 25.0,
        sun_deg: [-55.0, 22.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "rollers",
        location: [-4.29527, 55.70017, 15.0],
        heading_deg: 37.0,
        depression_deg: 25.0,
        sun_deg: [65.0, 31.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "glass",
        location: [46.7184, 7.9668, 613.0],
        heading_deg: 254.0,
        depression_deg: 9.0,
        sun_deg: [25.0, 9.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "mirror-bay",
        location: [-16.542, -151.794, 9.4],
        heading_deg: 125.0,
        depression_deg: 10.0,
        sun_deg: [-19.0, 12.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "coast",
        location: [-16.503, -151.781, 280.0],
        heading_deg: 118.0,
        depression_deg: 7.0,
        sun_deg: [45.0, 26.0],
        ..LAGOON
    },
    View {
        name: "surf",
        location: [-16.542, -151.794, 60.0],
        heading_deg: 125.0,
        depression_deg: 12.0,
        sun_deg: [8.0, 14.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "beach",
        location: [-16.5041, -151.7790, 92.0],
        heading_deg: 120.0,
        depression_deg: 22.0,
        sun_deg: [-42.0, 28.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "shoal",
        location: [-16.556, -151.724, 580.0],
        heading_deg: 20.0,
        depression_deg: 33.0,
        sun_deg: [-12.0, 32.0],
        ..LAGOON
    },
    View {
        name: "sunset",
        sun_deg: [6.0, 4.0],
        depression_deg: 19.0,
        ..LAGOON
    },
    View {
        name: "sunset-reef",
        sun_deg: [6.0, 4.0],
        depression_deg: 19.0,
        weather: WeatherPreset::Custom,
        ..LAGOON
    },
    View {
        name: "reef",
        weather: WeatherPreset::FairWeatherCumulus,
        ..LAGOON
    },
    View {
        name: "lake",
        weather: WeatherPreset::ClearIsa,
        sun_deg: [38.0, 25.0],
        depression_deg: 21.0,
        ..CLOUDS
    },
    View {
        name: "lake-low",
        location: [46.711, 7.943, 668.0],
        heading_deg: 59.0,
        depression_deg: 9.0,
        sun_deg: [26.0, 14.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "fjord",
        location: [67.906, 13.070, 735.0],
        heading_deg: 322.0,
        depression_deg: 15.0,
        sun_deg: [-112.0, 16.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "inlet",
        location: [38.777, -75.088, 370.0],
        heading_deg: 285.0,
        depression_deg: 15.0,
        sun_deg: [-42.0, 22.0],
        weather: WeatherPreset::Custom,
    },
    CLOUDS,
    View {
        name: "compact",
        ..CLOUDS
    },
    View {
        name: "motion",
        location: [46.705, 7.862, 2_850.0],
        ..CLOUDS
    },
    View {
        name: "storm",
        location: [39.13, -75.47, 1_600.0],
        heading_deg: 66.0,
        depression_deg: -4.0,
        sun_deg: [63.0, 22.0],
        weather: WeatherPreset::ClearIsa,
    },
    View {
        name: "anvil",
        location: [39.13, -75.47, 9_830.0],
        heading_deg: 66.0,
        depression_deg: 12.0,
        ..DOVER
    },
    View {
        name: "storm-inside",
        location: [39.13, -75.47, 9_000.0],
        heading_deg: 221.0,
        depression_deg: -8.0,
        sun_deg: [55.0, 36.0],
        weather: WeatherPreset::ThunderstormSquall,
    },
    DOVER,
    View {
        name: "live",
        ..DOVER
    },
    View {
        name: "cloud-entry",
        location: [39.120184, -75.471157, 2_114.65],
        heading_deg: 90.0,
        depression_deg: 4.0,
        sun_deg: [52.0, 32.0],
        weather: WeatherPreset::FairWeatherCumulus,
    },
    View {
        name: "synthetic",
        weather: WeatherPreset::LiveSyntheticFeed,
        ..DOVER
    },
    View {
        name: "tops",
        depression_deg: 36.0,
        sun_deg: [62.0, 6.0],
        ..CLOUDS
    },
    View {
        name: "day",
        sun_deg: [35.0, 38.0],
        location: [46.705, 7.862, 2_300.0],
        ..CLOUDS
    },
    View {
        name: "congestus",
        location: [33.80, -84.05, 3_600.0],
        heading_deg: 130.0,
        depression_deg: 4.0,
        sun_deg: [118.0, 47.0],
        weather: WeatherPreset::Custom,
    },
    View {
        name: "eye",
        location: [38.92, -75.20, 2_600.0],
        heading_deg: 72.0,
        depression_deg: 2.0,
        sun_deg: [53.0, 32.0],
        ..CLOUDS
    },
    View {
        name: "eye-sky",
        location: [38.92, -75.20, 2_600.0],
        heading_deg: 68.0,
        depression_deg: -16.0,
        sun_deg: [-40.0, 42.0],
        ..CLOUDS
    },
    View {
        name: "hurricane-high",
        location: [38.92, -75.20, 62_000.0],
        heading_deg: 72.0,
        depression_deg: 88.0,
        sun_deg: [53.0, 32.0],
        ..CLOUDS
    },
    // 270 km south-west of the eye and 160 km from the outer edge of the storm.
    View {
        name: "hurricane-far",
        location: [36.385, -75.78, 10_000.0],
        heading_deg: 45.0,
        depression_deg: 0.0,
        sun_deg: [150.0, 38.0],
        ..CLOUDS
    },
    View {
        name: "hurricane-orbit",
        location: [38.92, -75.20, 205_000.0],
        heading_deg: 72.0,
        depression_deg: 88.0,
        sun_deg: [53.0, 32.0],
        ..CLOUDS
    },
    View {
        name: "eyewall",
        weather: WeatherPreset::HurricaneEyewall,
        location: [38.92, -75.20, 2_600.0],
        heading_deg: 72.0,
        depression_deg: 2.0,
        ..CLOUDS
    },
];

#[test]
fn an_offline_retake_replays_the_same_lightning_frames() -> Result<(), Box<dyn std::error::Error>> {
    use super::{CAPTURE_PROFILE, ControlInputs, SimTimeScale, WeatherShowcaseCase};

    let mut flight = crate::flight::Flight::new()?;
    let cfg = WeatherShowcaseCase::DistantThunderstorm.config();
    let mut take = || -> Result<Vec<f32>, Box<dyn std::error::Error>> {
        flight.apply_startup_weather_at(&cfg, CAPTURE_PROFILE.start_utc_unix_s())?;
        assert_eq!(
            flight.sim_epoch().start_utc()?.unix_seconds(),
            CAPTURE_PROFILE.start_utc_unix_s()
        );
        let mut pulses = Vec::new();
        for _ in 0..90 {
            let eye = flight.vehicle_state().position_ecef;
            let [cell, ..] = flight.weather_render_frame(eye, false).storms;
            pulses.push(cell.lightning_glow);
            flight.advance_by(1.0 / 30.0, ControlInputs::default(), SimTimeScale::RealTime)?;
        }
        Ok(pulses)
    };
    let first = take()?;
    assert!(first.contains(&0.0) && first.iter().any(|&flash| flash > 0.75));
    assert_eq!(first, take()?);
    Ok(())
}
