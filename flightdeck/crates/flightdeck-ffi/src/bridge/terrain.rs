//! C-ABI entry points for terrain and building colours in synthetic vision.
//!
//! An unknown ground elevation is passed as NaN.

use flightdeck_map::terrain::awareness::is_ground_inhibited;
use flightdeck_map::terrain::color_ramp::{
    AircraftHeight, TerrainColorMode, building_color_expression, quantized_altitude_m,
    terrain_color_expression,
};

use super::FlightDeckByteBuffer;
use super::fpl::json_ok;

/// An aircraft height rounded to the step the colours change by, in metres.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_svs_quantized_altitude_m(altitude_msl_m: f64) -> f64 {
    quantized_altitude_m(altitude_msl_m)
}

/// Whether the aircraft is so low that the ground below it is not coloured as a hazard.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_svs_ground_inhibited(
    altitude_msl_m: f64,
    ground_elevation_m: f64,
) -> bool {
    is_ground_inhibited(altitude_msl_m, Some(ground_elevation_m))
}

/// The MapLibre `color-relief-color` expression for terrain, as JSON.
///
/// `is_relative` colours terrain that is no hazard by how far it is below the aircraft, and not by
/// its elevation.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_svs_terrain_color_json(
    is_relative: bool,
    altitude_msl_m: f64,
    ground_elevation_m: f64,
) -> FlightDeckByteBuffer {
    let mode = if is_relative {
        TerrainColorMode::Relative
    } else {
        TerrainColorMode::Relief
    };
    json_ok(&terrain_color_expression(
        mode,
        aircraft_height(altitude_msl_m, ground_elevation_m),
    ))
}

/// The MapLibre `fill-extrusion-color` expression for buildings, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_svs_building_color_json(
    altitude_msl_m: f64,
    ground_elevation_m: f64,
) -> FlightDeckByteBuffer {
    json_ok(&building_color_expression(aircraft_height(
        altitude_msl_m,
        ground_elevation_m,
    )))
}

fn aircraft_height(altitude_msl_m: f64, ground_elevation_m: f64) -> AircraftHeight {
    AircraftHeight {
        altitude_msl_m,
        ground_elevation_m: ground_elevation_m.is_finite().then_some(ground_elevation_m),
    }
}
