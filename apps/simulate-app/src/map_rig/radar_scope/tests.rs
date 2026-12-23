use sim_geo::{Geodetic, UtcTime};
use sim_radar::{RadarPlatform, RadarSpec};
use sim_rf::{OpenSea, RfScene};
use sim_spacetime::{SimInstant, TICKS_PER_SECOND};
use sim_weather::WeatherWorld;

use super::*;

const BAND_BYTES: usize = (LIVE_FACE_PX * LIVE_FACE_BAND_PX * 4) as usize;

fn at(seconds: f64) -> SimInstant {
    SimInstant::from_ticks_u128((seconds * TICKS_PER_SECOND as f64) as u128)
}

/// One radial over a clear sea.
fn radar() -> WeatherRadar {
    let mut radar = WeatherRadar::new(RadarSpec::wp3d_lower_fuselage(), 1).expect("radar");
    let platform = RadarPlatform {
        at: at(0.0),
        position: Geodetic::from_degrees(38.0, -74.0, 3_000.0),
        velocity_ned_m_s: glam::DVec3::ZERO,
        heading_rad: 0.0,
        pitch_rad: 0.0,
        roll_rad: 0.0,
    };
    let scene = RfScene {
        air: &WeatherWorld::clear_earth(),
        surface: &OpenSea,
        utc: UtcTime::from_unix_seconds(1_780_000_000.0),
    };
    radar.advance(&platform, scene).expect("radial");
    radar
}

#[test]
fn a_flowing_picture_is_redrawn_in_bands_and_a_cut_one_whole() {
    let (radar, mut scope) = (radar(), RadarScope::new().expect("scope"));
    let mut shown = |seconds| {
        let (first, rgba) = scope.rows(&radar, ScopeUp::North, at(seconds));
        (first, rgba.len() / BAND_BYTES)
    };
    assert_eq!(shown(1.0), (0, 12));
    for band in 0..14 {
        let expected = (band % 12) * LIVE_FACE_BAND_PX;
        assert_eq!(shown(1.0 + f64::from(band) / 60.0), (expected, 1));
    }
    assert_eq!(shown(9.0), (0, 12));
    assert_eq!(shown(8.9), (0, 12));
}
