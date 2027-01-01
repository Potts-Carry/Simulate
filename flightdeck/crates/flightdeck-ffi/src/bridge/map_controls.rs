//! C-ABI entry points for the controls over the map: which there are, what a tap on them does, and
//! whether they are light or dark.

use core::ffi::c_char;

use flightdeck_map::map_buttons::{
    LEAST_LEAN_DEG, LeanButton, MapAttitude, MapFollow, lean_after_tap_deg, map_buttons,
};
use flightdeck_map::map_ground::{ControlsTone, MapGround, controls_tone};

use super::fpl::read_str;

/// The map shows a button that lays it flat.
pub const FLIGHTDECK_MAP_BUTTON_LAY_FLAT: u32 = 1;
/// The map shows a button that leans it over.
pub const FLIGHTDECK_MAP_BUTTON_LEAN: u32 = 1 << 1;
/// The map shows a compass, which turns it north up.
pub const FLIGHTDECK_MAP_BUTTON_COMPASS: u32 = 1 << 2;

/// The buttons that a map shows below the ones that are always there, as a sum of
/// `FLIGHTDECK_MAP_BUTTON_*`.
///
/// `pitch_deg` is the lean that the map has or is on its way to, `bearing_deg` the true bearing
/// that points up on the screen now.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_map_buttons(
    pitch_deg: f64,
    bearing_deg: f64,
    zoom: f64,
    turns_with_aircraft: bool,
) -> u32 {
    let buttons = map_buttons(&MapAttitude {
        pitch_deg,
        bearing_deg,
        zoom,
        turns_with_aircraft,
    });
    let lean = match buttons.lean {
        Some(LeanButton::LayFlat) => FLIGHTDECK_MAP_BUTTON_LAY_FLAT,
        Some(LeanButton::Lean) => FLIGHTDECK_MAP_BUTTON_LEAN,
        None => 0,
    };
    let compass = if buttons.compass {
        FLIGHTDECK_MAP_BUTTON_COMPASS
    } else {
        0
    };
    lean | compass
}

/// Degrees that a map leans before it counts as leaning. One that leans less is laid flat when the
/// fingers leave it.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_map_least_lean_deg() -> f64 {
    LEAST_LEAN_DEG
}

/// The lean in degrees that a tap on the button gives a map that leans by `pitch_deg`, or is on its
/// way to that lean.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_map_lean_after_tap_deg(pitch_deg: f64) -> f64 {
    lean_after_tap_deg(pitch_deg)
}

/// The map stays where it was put.
pub const FLIGHTDECK_MAP_FOLLOW_FREE: u32 = 0;
/// The map keeps the aircraft in the middle and north at the top.
pub const FLIGHTDECK_MAP_FOLLOW_NORTH_UP: u32 = 1;
/// The map keeps the aircraft in the middle and turns with it.
pub const FLIGHTDECK_MAP_FOLLOW_TRACK_UP: u32 = 2;

const fn follow(code: u32) -> MapFollow {
    match code {
        FLIGHTDECK_MAP_FOLLOW_NORTH_UP => MapFollow::NorthUp,
        FLIGHTDECK_MAP_FOLLOW_TRACK_UP => MapFollow::TrackUp,
        _ => MapFollow::Free,
    }
}

const fn follow_code(follow: MapFollow) -> u32 {
    match follow {
        MapFollow::Free => FLIGHTDECK_MAP_FOLLOW_FREE,
        MapFollow::NorthUp => FLIGHTDECK_MAP_FOLLOW_NORTH_UP,
        MapFollow::TrackUp => FLIGHTDECK_MAP_FOLLOW_TRACK_UP,
    }
}

/// The `FLIGHTDECK_MAP_FOLLOW_*` after a tap on the button that finds the aircraft. An unknown code
/// counts as a map that stays where it was put.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_map_follow_after_tap(code: u32) -> u32 {
    follow_code(follow(code).after_follow_tap())
}

/// The `FLIGHTDECK_MAP_FOLLOW_*` after a tap on the compass.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_map_follow_after_compass_tap(code: u32) -> u32 {
    follow_code(follow(code).after_compass_tap())
}

/// The plain dark map.
pub const FLIGHTDECK_MAP_GROUND_DARK: u32 = 0;
/// Shaded relief.
pub const FLIGHTDECK_MAP_GROUND_RELIEF: u32 = 1;
/// Pictures from above.
pub const FLIGHTDECK_MAP_GROUND_PHOTO: u32 = 2;
/// A chart as it is printed.
pub const FLIGHTDECK_MAP_GROUND_CHART: u32 = 3;
/// Another planet than the Earth.
pub const FLIGHTDECK_MAP_GROUND_PLANET: u32 = 4;
/// The view from the aircraft.
pub const FLIGHTDECK_MAP_GROUND_OUTLOOK: u32 = 5;

const fn ground(code: u32) -> MapGround {
    match code {
        FLIGHTDECK_MAP_GROUND_RELIEF => MapGround::Relief,
        FLIGHTDECK_MAP_GROUND_PHOTO => MapGround::Photo,
        FLIGHTDECK_MAP_GROUND_CHART => MapGround::Chart,
        FLIGHTDECK_MAP_GROUND_PLANET => MapGround::Planet,
        FLIGHTDECK_MAP_GROUND_OUTLOOK => MapGround::Outlook,
        _ => MapGround::Dark,
    }
}

/// What the map of the Earth is drawn on, as `FLIGHTDECK_MAP_GROUND_*`, for a `base_surface` and a
/// `chart_overlay` as `flightdeck_set_layers_json` takes them. The dark map when they cannot be read.
///
/// # Safety
///
/// `base_surface` and `chart_overlay` must each be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_map_ground(
    base_surface: *const c_char,
    chart_overlay: *const c_char,
) -> u32 {
    // SAFETY: Same contract as this function.
    let (surface, chart) = unsafe { (read_str(base_surface), read_str(chart_overlay)) };
    match MapGround::of_layers(surface.unwrap_or_default(), chart.unwrap_or_default()) {
        MapGround::Dark => FLIGHTDECK_MAP_GROUND_DARK,
        MapGround::Relief => FLIGHTDECK_MAP_GROUND_RELIEF,
        MapGround::Photo => FLIGHTDECK_MAP_GROUND_PHOTO,
        MapGround::Chart => FLIGHTDECK_MAP_GROUND_CHART,
        MapGround::Planet => FLIGHTDECK_MAP_GROUND_PLANET,
        MapGround::Outlook => FLIGHTDECK_MAP_GROUND_OUTLOOK,
    }
}

/// Controls are clear, with white signs.
pub const FLIGHTDECK_MAP_TONE_DARK: u32 = 0;
/// Controls are clear and shaded, with white signs.
pub const FLIGHTDECK_MAP_TONE_SHADED: u32 = 1;
/// Controls are light, with dark signs.
pub const FLIGHTDECK_MAP_TONE_LIGHT: u32 = 2;

/// How the controls look over a map on `FLIGHTDECK_MAP_GROUND_*`, as `FLIGHTDECK_MAP_TONE_*`.
///
/// `brightness` is how bright the drawn map is where controls stand, from 0 to 1. `now` is how they
/// look so far, which they keep while the map is neither light nor dark.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_map_controls_tone(code: u32, brightness: f64, now: u32) -> u32 {
    let now = match now {
        FLIGHTDECK_MAP_TONE_LIGHT => ControlsTone::Light,
        FLIGHTDECK_MAP_TONE_SHADED => ControlsTone::Shaded,
        _ => ControlsTone::Dark,
    };
    match controls_tone(ground(code), brightness, now) {
        ControlsTone::Dark => FLIGHTDECK_MAP_TONE_DARK,
        ControlsTone::Shaded => FLIGHTDECK_MAP_TONE_SHADED,
        ControlsTone::Light => FLIGHTDECK_MAP_TONE_LIGHT,
    }
}
