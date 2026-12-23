use super::*;
use crate::aloft::AloftForecast;

const GFS: &[u8] = include_bytes!("../../fixtures/gfs_0p25_2026122300_f012_nyc.grib2");
const NOON_Z: i64 = 1_798_027_200;

fn barb(from_deg: f64, speed_kt: f64) -> Vec<Value> {
    let mut features = Vec::new();
    Barb {
        lat: 0.001,
        lon: 0.0,
        from_rad: from_deg.to_radians(),
        size_deg: 1.0,
    }
    .draw(speed_kt, &mut features);
    features
}

fn parts<'a>(features: &'a [Value], part: &str) -> Vec<&'a Value> {
    features
        .iter()
        .filter(|feature| feature["properties"]["part"] == part)
        .collect()
}

#[test]
fn the_shaft_points_into_the_wind() {
    let features = barb(270.0, 10.0);
    let shaft = &features[0]["geometry"]["coordinates"][0];
    assert!(
        (shaft[1][0].as_f64().unwrap() + 1.0).abs() < 1e-9,
        "{shaft}"
    );
    assert!(
        (shaft[1][1].as_f64().unwrap() - 0.001).abs() < 1e-9,
        "{shaft}"
    );
}

#[test]
fn feathers_add_up_to_the_speed() {
    // 65 kt: one pennant, one long and one short feather besides the shaft.
    let features = barb(0.0, 65.0);
    assert_eq!(parts(&features, "pennant").len(), 1);
    let lines = parts(&features, "line")[0]["geometry"]["coordinates"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(lines, 3);
    assert_eq!(parts(&barb(0.0, 2.0), "calm").len(), 1);
}

#[test]
fn barbs_cover_the_forecast_and_nothing_outside_it() {
    let mut winds = AloftSeries::default();
    winds.insert(AloftForecast::from_grib2(GFS).unwrap());
    let query = BarbQuery {
        west: -80.0,
        south: 36.0,
        east: -70.0,
        north: 46.0,
        altitude_ft: 6_000.0,
        at_unix: NOON_Z,
    };
    let drawn = wind_barbs(&query, &winds);
    let barbs = parts(drawn["features"].as_array().unwrap(), "line");
    assert!(!barbs.is_empty());
    for barb in barbs {
        let at = &barb["geometry"]["coordinates"][0][0];
        assert!(
            winds
                .sample(
                    at[1].as_f64().unwrap(),
                    at[0].as_f64().unwrap(),
                    SampleAltitude::Msl(6_000.0),
                    NOON_Z
                )
                .is_some()
        );
    }
    let elsewhere = BarbQuery {
        west: 0.0,
        east: 10.0,
        ..query
    };
    assert_eq!(
        wind_barbs(&elsewhere, &winds)["features"],
        Value::Array(Vec::new())
    );
}

#[test]
fn the_grid_stays_put_while_the_map_moves() {
    let query = BarbQuery {
        west: -75.0,
        south: 40.0,
        east: -73.0,
        north: 41.5,
        altitude_ft: 6_000.0,
        at_unix: NOON_Z,
    };
    let moved = BarbQuery {
        west: -74.9,
        east: -72.9,
        ..query
    };
    assert_eq!(grid_step(&query), 0.2);
    assert_eq!(grid_step(&moved), 0.2);
}

#[test]
fn barbs_fit_between_their_neighbours_at_every_zoom() {
    let mut span = 0.05;
    while span < 90.0 {
        let query = BarbQuery {
            west: -75.0,
            south: 40.0,
            east: -75.0 + span,
            north: 40.0,
            altitude_ft: 6_000.0,
            at_unix: NOON_Z,
        };
        let shafts_apart = grid_step(&query) / (span * SHAFT);
        assert!(
            (1.7..=4.5).contains(&shafts_apart),
            "{span}: {shafts_apart}"
        );
        span *= 1.07;
    }
}

#[test]
fn labels_stand_clear_of_their_barb() {
    for from_deg in (0..360).step_by(15) {
        let barb = Barb {
            lat: 0.0,
            lon: 0.0,
            from_rad: f64::from(from_deg).to_radians(),
            size_deg: 1.0,
        };
        let [east, north] = barb.label_position();
        let [shaft_east, shaft_north] = barb.at(1.0, 0.0);
        assert!(
            east * shaft_east + north * shaft_north < -0.5,
            "{from_deg}: {east} {north}"
        );
    }
}
