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
        location: [39.13, -75.47, 9_730.0],
        heading_deg: 66.0,
        depression_deg: 12.0,
        sun_deg: [55.0, 36.0],
        weather: WeatherPreset::ClearIsa,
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
