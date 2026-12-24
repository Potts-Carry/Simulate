use super::*;
use crate::terrain::awareness::{CAUTION_BELOW_M, WARNING_BELOW_M};

const MODES: [TerrainColorMode; 2] = [TerrainColorMode::Relief, TerrainColorMode::Relative];

fn height(altitude_msl_m: f64, ground_elevation_m: Option<f64>) -> AircraftHeight {
    AircraftHeight {
        altitude_msl_m,
        ground_elevation_m,
    }
}

fn starts_at(stops: &[ColorStop], color: Rgb) -> f64 {
    stops
        .iter()
        .find(|stop| stop.color == color)
        .map_or(f64::NAN, |stop| stop.elevation_m)
}

#[test]
fn stops_rise_at_every_height_and_over_every_ground() {
    for altitude_m in [
        -80.0, 0.0, 5.0, 100.0, 300.0, 900.0, 914.4, 2_500.0, 6_000.0, 12_000.0,
    ] {
        for ground_m in [None, Some(altitude_m - 2.0), Some(altitude_m - 500.0)] {
            let height = height(altitude_m, ground_m);
            let ramps = MODES
                .map(|mode| terrain_stops(mode, height))
                .into_iter()
                .chain([building_stops(height)]);
            for stops in ramps {
                assert!((2..=64).contains(&stops.len()), "{height:?}");
                assert!(
                    stops
                        .windows(2)
                        .all(|pair| pair[1].elevation_m > pair[0].elevation_m),
                    "{height:?}: {stops:?}"
                );
            }
        }
    }
}

#[test]
fn a_runway_is_not_coloured_as_a_hazard_to_an_aircraft_on_it() {
    let stops = terrain_stops(TerrainColorMode::Relief, height(1.5, Some(0.0)));
    assert!(starts_at(&stops, CAUTION_START) > 45.0);
    assert!(starts_at(&stops, WARNING_START) > 120.0);
}

#[test]
fn an_aircraft_at_3000_ft_has_caution_from_2000_ft_and_warning_from_2900_ft() {
    // 3,000 ft is 914.4 m, which rounds to 915 m.
    let height = height(914.4, Some(0.0));
    let ramps = MODES
        .map(|mode| terrain_stops(mode, height))
        .into_iter()
        .chain([building_stops(height)]);
    for stops in ramps {
        let caution_m = starts_at(&stops, CAUTION_START);
        let warning_m = starts_at(&stops, WARNING_START);
        assert!((caution_m - (915.0 - CAUTION_BELOW_M)).abs() < 1.0);
        assert!((warning_m - (915.0 - WARNING_BELOW_M)).abs() < 1.0);
    }
}

#[test]
fn an_expression_is_what_maplibre_reads() {
    let height = height(914.4, Some(0.0));
    for expression in [
        terrain_color_expression(TerrainColorMode::Relief, height),
        building_color_expression(height),
    ] {
        let parts = expression.as_array().unwrap();
        assert_eq!(parts[0], "interpolate");
        assert_eq!(parts[1], json!(["linear"]));
        assert_eq!(parts[2], json!(["elevation"]));
        assert_eq!(parts.len() % 2, 1);
        for stop in parts[3..].as_chunks::<2>().0 {
            assert!(stop[0].is_number());
            let color = stop[1].as_str().unwrap();
            assert!(color.starts_with('#') && color.len() == 7);
        }
    }
}

#[test]
fn an_unknown_height_still_gives_colours() {
    assert_eq!(quantized_altitude_m(f64::NAN), 300.0);
    assert_eq!(quantized_altitude_m(914.4), 915.0);
    let stops = terrain_stops(TerrainColorMode::Relief, height(f64::NAN, None));
    assert!(stops.iter().all(|stop| stop.elevation_m.is_finite()));
}
