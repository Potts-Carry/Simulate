use glam::DVec3;
use sim_geo::Geodetic;
use sim_rf::RfScene;
use sim_spacetime::{SimInstant, TICKS_PER_SECOND};

use super::*;
use crate::fixtures::{Rain, Unmapped, from_home_m, home, utc};
use crate::{RadarPlatform, RadarSpec};

const SIDE: u32 = 256;

fn screen() -> PpiScreen {
    PpiScreen::new(PpiStyle {
        size_px: SIDE,
        ..PpiStyle::default()
    })
    .unwrap()
}

/// A full turn over 30 mm/h of rain east of the antenna, 15 to 25 km out.
fn rain_to_the_east() -> WeatherRadar {
    let mut radar = WeatherRadar::new(RadarSpec::wp3d_lower_fuselage(), 1).unwrap();
    radar.set_controls(RadarControls {
        range_nm: 20.0,
        ..RadarControls::default()
    });
    let air = Rain(|at: &Geodetic| {
        let east = at.lon_rad > home(0.0).lon_rad;
        if east && (15.0e3..25.0e3).contains(&from_home_m(at)) {
            30.0
        } else {
            0.0
        }
    });
    for seconds in [0, 29] {
        let platform = RadarPlatform {
            at: SimInstant::from_ticks_u128(seconds * u128::from(TICKS_PER_SECOND)),
            position: home(6_000.0),
            velocity_ned_m_s: DVec3::ZERO,
            heading_rad: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
        };
        let scene = RfScene {
            air: &air,
            surface: &Unmapped,
            emitters: &[],
            utc: utc(),
        };
        radar.advance(&platform, scene).unwrap();
    }
    radar
}

/// The colour `right` and `down` of the middle, in scope radii.
fn colour(picture: &[u8], right: f64, down: f64) -> [u8; 3] {
    let half = f64::from(SIDE) * 0.5;
    let pixel = |v: f64| ((v * RIM + 1.0) * half) as usize;
    let at = (pixel(down) * SIDE as usize + pixel(right)) * 4;
    [picture[at], picture[at + 1], picture[at + 2]]
}

#[test]
fn echoes_stand_where_the_rain_is() {
    let radar = rain_to_the_east();
    let mut screen = screen();
    // 20 km on a 20 mile scope, clear of the rings.
    let out = 20.0 / 37.04;
    let picture = screen.draw(&radar, ScopeUp::North);
    assert_eq!(picture.len(), (SIDE * SIDE * 4) as usize);
    assert!(
        COLOURS[4..]
            .iter()
            .any(|(_, c)| *c == colour(picture, out, 0.02))
    );
    assert_eq!(colour(picture, -out, 0.02), BACKGROUND);
    assert_eq!(colour(picture, 0.3, 0.02), BACKGROUND);
    // Nose east: the same rain now stands over the top.
    let picture = screen.draw(&radar, ScopeUp::Heading(90.0));
    assert!(
        COLOURS[4..]
            .iter()
            .any(|(_, c)| *c == colour(picture, 0.02, -out))
    );
    assert_eq!(colour(picture, 0.02, out), BACKGROUND);
    let north = screen.draw(&radar, ScopeUp::North).to_vec();
    assert_eq!(screen.draw(&radar, ScopeUp::Heading(f64::NAN)), north);
}

#[test]
fn a_set_switched_off_leaves_an_empty_scope() {
    let mut radar = rain_to_the_east();
    radar.set_controls(RadarControls {
        transmitting: false,
        ..radar.controls()
    });
    let mut screen = screen();
    let picture = screen.draw(&radar, ScopeUp::North);
    let echo = |pixel: &[u8; 4]| COLOURS.iter().any(|(_, c)| pixel.starts_with(c));
    assert!(!picture.as_chunks::<4>().0.iter().any(echo));
    assert_eq!(colour(picture, 0.6, 0.02), BACKGROUND);
}

#[test]
fn turning_a_knob_changes_the_picture_at_once() {
    let mut radar = rain_to_the_east();
    let mut screen = screen();
    let before = screen.draw(&radar, ScopeUp::North).to_vec();
    let out = 20.0 / 37.04;
    let controls = radar.controls();
    radar.set_controls(RadarControls {
        gain_db: -40.0,
        ..controls
    });
    let dark = screen.draw(&radar, ScopeUp::North).to_vec();
    assert_ne!(colour(&before, out, 0.02), BACKGROUND);
    assert_eq!(colour(&dark, out, 0.02), BACKGROUND);
    radar.set_controls(RadarControls {
        range_nm: 40.0,
        ..controls
    });
    let wide = screen.draw(&radar, ScopeUp::North).to_vec();
    assert_eq!(colour(&wide, out, 0.02), BACKGROUND);
    assert_ne!(colour(&wide, 0.5 * out, 0.02), BACKGROUND);
    // Only the lettering tells one tilt from another until the next sweep.
    radar.set_controls(RadarControls {
        tilt_deg: 3.0,
        ..controls
    });
    let tilted = screen.draw(&radar, ScopeUp::North);
    assert_ne!(before, tilted);
    let rows = 0..(SIDE * SIDE * 4 * 9 / 10) as usize;
    assert_eq!(before[rows.clone()], tilted[rows]);
}

#[test]
fn a_screen_too_small_or_too_large_to_draw_is_refused() {
    for size_px in [0, 63, 4097] {
        let style = PpiStyle {
            size_px,
            ..PpiStyle::default()
        };
        assert!(matches!(
            PpiScreen::new(style),
            Err(RadarError::InvalidScreen { size_px: refused, .. }) if refused == size_px
        ));
    }
    let style = PpiStyle {
        size_px: 64,
        ..PpiStyle::default()
    };
    assert_eq!(PpiScreen::new(style).unwrap().size_px(), 64);
}

#[test]
fn ring_labels_give_the_miles_the_rings_stand_at() {
    assert_eq!(miles(80.0 / 4.0), "20");
    assert_eq!(miles(50.0 / 4.0), "12.5");
    assert_eq!(miles(25.0 / 4.0), "6.25");
    assert_eq!(miles(100.0), "100");
}

#[test]
fn every_letter_the_scope_writes_has_a_shape() {
    let mut shapes = std::collections::BTreeSet::new();
    for letter in "ABCDEFGHIJKLMNPQRSTUVWXYZ0123456789-+./".chars() {
        let mut pen = Pen::on_square(64);
        pen.text(&letter.to_string(), [0.0, 0.0], 1.0, Anchor::Middle);
        let cover = pen.into_cover();
        assert!(cover.contains(&255), "{letter} is blank");
        assert!(shapes.insert(cover), "{letter} looks like another");
    }
}

#[test]
fn rows_drawn_apart_make_the_same_picture() {
    let radar = rain_to_the_east();
    let up = ScopeUp::Heading(33.0);
    let expected = screen().draw(&radar, up).to_vec();
    let mut apart = screen();
    let mut picture = Vec::new();
    for first in (0..SIDE).step_by(32) {
        picture.extend_from_slice(apart.draw_rows(&radar, up, first..first + 32));
    }
    assert!(picture == expected);
    assert!(apart.draw_rows(&radar, up, SIDE..SIDE + 32).is_empty());
}
