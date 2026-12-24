use glam::DVec3;
use sim_atmosphere::AtmosphereField;
use sim_rf::RfScene;
use sim_spacetime::{SimInstant, TICKS_PER_SECOND};

use super::*;
use crate::RadarPlatform;
use crate::fixtures::{Rain, Unmapped, WIND_M_S, home, utc};
use crate::tail::{OwnMotion, TailSpec};

const SIDE: u32 = 256;
const HEIGHT_M: f64 = 6_000.0;

/// A set flown over the test home for `seconds` with its nose at `heading_deg`
/// and its wings banked by `roll_deg`, looking 20 km to either side.
fn flown(air: &dyn AtmosphereField, seconds: u32, [heading_deg, roll_deg]: [f64; 2]) -> TailRadar {
    let spec = TailSpec {
        gate_m: 300.0,
        gates: 80,
        rays_per_sweep: 180,
        ..TailSpec::wp3d_tail()
    };
    let mut radar = TailRadar::new(spec, 4).unwrap();
    radar.set_controls(TailControls {
        range_km: 20.0,
        // Under the melting level: the test world's rain falls as rain.
        wind_height_km: 4.5,
        ..TailControls::default()
    });
    let (sin, cos) = heading_deg.to_radians().sin_cos();
    let velocity_ned_m_s = DVec3::new(cos, sin, 0.0) * 120.0;
    for second in 0..=seconds {
        let platform = RadarPlatform {
            at: SimInstant::from_ticks_u128(u128::from(second) * u128::from(TICKS_PER_SECOND)),
            position: after(second, heading_deg),
            velocity_ned_m_s,
            heading_rad: heading_deg.to_radians(),
            pitch_rad: 0.0,
            roll_rad: roll_deg.to_radians(),
        };
        let own = OwnMotion {
            velocity_ned_m_s,
            wind_ned_m_s: DVec3::new(0.0, WIND_M_S, 0.0),
        };
        let scene = RfScene {
            air,
            surface: &Unmapped,
            emitters: &[],
            utc: utc(),
        };
        radar.advance(&platform, &own, scene).unwrap();
    }
    radar
}

fn after(seconds: u32, heading_deg: f64) -> Geodetic {
    let (sin, cos) = heading_deg.to_radians().sin_cos();
    let gone = 120.0 * f64::from(seconds) / 6.37e6;
    let from = home(HEIGHT_M);
    Geodetic {
        lat_rad: from.lat_rad + gone * cos,
        lon_rad: from.lon_rad + gone * sin / from.lat_rad.cos(),
        ..from
    }
}

fn view(seconds: u32, heading_deg: f64) -> TailView {
    TailView {
        position: after(seconds, heading_deg),
        heading_deg,
    }
}

/// Colour at `(x, y)` in halves of the picture's side from its middle.
fn pixel(picture: &[u8], [x, y]: [f64; 2]) -> [u8; 3] {
    let at = |v: f64| ((v + 1.0) * 0.5 * f64::from(SIDE)) as usize;
    let first = (at(y) * SIDE as usize + at(x)) * 4;
    [picture[first], picture[first + 1], picture[first + 2]]
}

/// A place in `panel`, by shares of the range and km of height.
fn spot(panel: Panel, across: f64, height_km: f64) -> [f64; 2] {
    [
        0.5 * (LEFT + RIGHT) + across * 0.5 * (RIGHT - LEFT),
        panel.bottom + (panel.top - panel.bottom) * height_km / TOP_KM,
    ]
}

fn lon_of_home() -> f64 {
    home(0.0).lon_rad
}

#[test]
fn rain_to_the_right_of_the_nose_shows_on_the_right() {
    let east = Rain(|at: &Geodetic| {
        if at.lon_rad > lon_of_home() {
            10.0
        } else {
            0.0
        }
    });
    for (heading_deg, lit, dark) in [(0.0, 0.5, -0.5), (180.0, -0.5, 0.5)] {
        let radar = flown(&east, 5, [heading_deg, 0.0]);
        let mut screen = TailScreen::new(SIDE).unwrap();
        let picture = screen.draw(&radar, &view(5, heading_deg));
        let at = |across| pixel(picture, spot(ECHO, across, 7.5));
        assert_eq!(at(dark), BACKGROUND, "heading {heading_deg}");
        assert_ne!(at(lit), BACKGROUND, "heading {heading_deg}");
    }
}

#[test]
fn the_slices_stay_level_in_a_bank() {
    // Rain fills the air below 6 km only: the picture's lower part.
    let low = Rain(|at: &Geodetic| if at.height_m < HEIGHT_M { 10.0 } else { 0.0 });
    let radar = flown(&low, 5, [0.0, 30.0]);
    let mut screen = TailScreen::new(SIDE).unwrap();
    let picture = screen.draw(&radar, &view(5, 0.0));
    for across in [-0.6, -0.3, 0.3, 0.6] {
        let at = |height_km| pixel(picture, spot(ECHO, across, height_km));
        assert_ne!(at(3.0), BACKGROUND, "{across}");
        assert_eq!(at(9.0), BACKGROUND, "{across}");
    }
}

#[test]
fn a_wind_from_the_left_blows_toward_the_set_there_and_away_on_the_right() {
    let radar = flown(&Rain(|_: &Geodetic| 10.0), 5, [0.0, 0.0]);
    let mut screen = TailScreen::new(SIDE).unwrap();
    let picture = screen.draw(&radar, &view(5, 0.0));
    let at = |across| pixel(picture, spot(SPEED, across, 7.0));
    let [left, right] = [at(-0.5), at(0.5)];
    assert!(left[2] > left[0], "{left:?}");
    assert!(right[0] > right[2], "{right:?}");
}

#[test]
fn the_map_shows_the_wind_with_the_nose_up() {
    for (heading_deg, want) in [(0.0, [WIND_M_S, 0.0]), (90.0, [0.0, -WIND_M_S])] {
        let radar = flown(&Rain(|_: &Geodetic| 10.0), 90, [heading_deg, 0.0]);
        let mut map = WindMap::default();
        map.gather(&radar, &view(90, heading_deg), &radar.controls());
        let mut seen = 0;
        for column in -5..=5 {
            let Some(wind) = map.at(f64::from(column) * 0.05, 0.3) else {
                continue;
            };
            seen += 1;
            let off = wind.distance(DVec2::from_array(want));
            assert!(off < 3.0, "heading {heading_deg}: {wind}");
        }
        assert!(seen >= 6, "{seen} winds at heading {heading_deg}");
        assert!(map.at(0.0, -0.1).is_none() && map.at(1.1, 0.3).is_none());
    }
}

#[test]
fn a_picture_drawn_in_bands_is_the_picture_drawn_at_once() {
    let radar = flown(&Rain(|_: &Geodetic| 10.0), 20, [0.0, 0.0]);
    let view = view(20, 0.0);
    let mut whole = TailScreen::new(SIDE).unwrap();
    let whole = whole.draw(&radar, &view).to_vec();
    let mut banded = TailScreen::new(SIDE).unwrap();
    let mut rows = Vec::new();
    for first in (0..SIDE).step_by(64) {
        rows.extend_from_slice(banded.draw_rows(&radar, &view, first..first + 64));
    }
    assert!(whole == rows);
    assert_eq!(banded.draw_rows(&radar, &view, SIDE..SIDE + 9).len(), 0);
}

#[test]
fn a_set_switched_off_shows_empty_panels() {
    let mut radar = flown(&Rain(|_: &Geodetic| 10.0), 20, [0.0, 0.0]);
    radar.set_controls(TailControls {
        transmitting: false,
        ..radar.controls()
    });
    let mut screen = TailScreen::new(SIDE).unwrap();
    let picture = screen.draw(&radar, &view(20, 0.0));
    for spot in [spot(ECHO, 0.5, 7.5), spot(SPEED, 0.5, 7.5), [0.33, 0.4]] {
        assert_eq!(pixel(picture, spot), BACKGROUND);
    }
}

#[test]
fn knobs_past_their_stops_are_held_and_odd_sizes_are_refused() {
    let mut radar = flown(&Rain(|_: &Geodetic| 0.0), 0, [0.0, 0.0]);
    radar.set_controls(TailControls {
        range_km: 900.0,
        wind_height_km: f64::NAN,
        ..radar.controls()
    });
    let held = radar.controls();
    assert_eq!((held.range_km, held.wind_height_km), (24.0, 3.5));
    assert!(matches!(
        TailScreen::new(8),
        Err(RadarError::InvalidScreen { size_px: 8, .. })
    ));
}
