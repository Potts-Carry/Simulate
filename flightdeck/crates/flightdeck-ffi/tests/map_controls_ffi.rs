//! Integration tests for the entry points of the controls over the map.

use core::ptr;
use std::ffi::CString;

use flightdeck_ffi::*;

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}

#[test]
fn the_buttons_of_a_map_reach_the_host() {
    let (street, region) = (16.0, 8.0);
    assert_eq!(flightdeck_map_buttons(0.0, 0.0, region, false), 0);
    assert_eq!(
        flightdeck_map_buttons(0.0, 0.0, street, false),
        FLIGHTDECK_MAP_BUTTON_LEAN
    );
    assert_eq!(
        flightdeck_map_buttons(45.0, 30.0, region, false),
        FLIGHTDECK_MAP_BUTTON_LAY_FLAT | FLIGHTDECK_MAP_BUTTON_COMPASS
    );
    assert_eq!(
        flightdeck_map_buttons(0.0, 0.0, region, true),
        FLIGHTDECK_MAP_BUTTON_COMPASS
    );
    assert!(flightdeck_map_least_lean_deg() > 0.0);
}

#[test]
fn what_a_tap_does_reaches_the_host() {
    assert!(flightdeck_map_lean_after_tap_deg(0.0) > flightdeck_map_least_lean_deg());
    assert!(flightdeck_map_lean_after_tap_deg(60.0).abs() < f64::EPSILON);

    let (free, north, track) = (
        FLIGHTDECK_MAP_FOLLOW_FREE,
        FLIGHTDECK_MAP_FOLLOW_NORTH_UP,
        FLIGHTDECK_MAP_FOLLOW_TRACK_UP,
    );
    assert_eq!(flightdeck_map_follow_after_tap(free), north);
    assert_eq!(flightdeck_map_follow_after_tap(north), track);
    assert_eq!(flightdeck_map_follow_after_tap(track), north);
    assert_eq!(flightdeck_map_follow_after_compass_tap(track), north);
    assert_eq!(flightdeck_map_follow_after_compass_tap(free), free);
    assert_eq!(flightdeck_map_follow_after_compass_tap(99), free);
}

#[test]
fn what_the_map_is_drawn_on_reaches_the_host() {
    let ground = |surface: &str, chart: &str| {
        let (surface, chart) = (cstr(surface), cstr(chart));
        unsafe { flightdeck_map_ground(surface.as_ptr(), chart.as_ptr()) }
    };
    assert_eq!(ground("vectorDark", "none"), FLIGHTDECK_MAP_GROUND_DARK);
    assert_eq!(ground("terrain", "none"), FLIGHTDECK_MAP_GROUND_RELIEF);
    assert_eq!(ground("satellite", "none"), FLIGHTDECK_MAP_GROUND_PHOTO);
    assert_eq!(ground("satellite", "vfr"), FLIGHTDECK_MAP_GROUND_CHART);
    let unread = unsafe { flightdeck_map_ground(ptr::null(), ptr::null()) };
    assert_eq!(unread, FLIGHTDECK_MAP_GROUND_DARK);

    let tone = |code| flightdeck_map_controls_tone(code, 0.9, FLIGHTDECK_MAP_TONE_DARK);
    for (code, looks) in [
        (FLIGHTDECK_MAP_GROUND_DARK, FLIGHTDECK_MAP_TONE_DARK),
        (FLIGHTDECK_MAP_GROUND_RELIEF, FLIGHTDECK_MAP_TONE_LIGHT),
        (FLIGHTDECK_MAP_GROUND_PHOTO, FLIGHTDECK_MAP_TONE_SHADED),
        (FLIGHTDECK_MAP_GROUND_CHART, FLIGHTDECK_MAP_TONE_LIGHT),
        (FLIGHTDECK_MAP_GROUND_PLANET, FLIGHTDECK_MAP_TONE_SHADED),
        (FLIGHTDECK_MAP_GROUND_OUTLOOK, FLIGHTDECK_MAP_TONE_SHADED),
        (99, FLIGHTDECK_MAP_TONE_DARK),
    ] {
        assert_eq!(tone(code), looks, "{code}");
    }
    let neither = 0.5;
    for now in [FLIGHTDECK_MAP_TONE_SHADED, FLIGHTDECK_MAP_TONE_LIGHT] {
        assert_eq!(
            flightdeck_map_controls_tone(FLIGHTDECK_MAP_GROUND_CHART, neither, now),
            now
        );
    }
}
