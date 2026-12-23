use super::*;
use crate::fixtures::{from_home_m, home};

#[test]
fn the_beam_climbs_away_from_the_curving_earth() {
    let level = BentEarth::from_height(0.0).height_m(100.0e3, 0.0);
    assert!((level - 588.215).abs() < 0.01, "{level}");
    let up = BentEarth::from_height(3_000.0).height_m(100.0e3, 1.0_f64.to_radians());
    assert!((up - 5_332.948).abs() < 0.01, "{up}");
}

#[test]
fn the_sea_is_seen_from_right_below_out_to_the_horizon() {
    let earth = BentEarth::from_height(3_000.0);
    assert_eq!(earth.sight_ground(2_999.0, 0.0), None);
    let near = earth.sight_ground(3_001.0, 0.0).unwrap();
    assert!(near.elevation_rad.to_degrees() < -88.0);
    let horizon_m = 225_851.7;
    let before = earth.sight_ground(horizon_m - 10.0, 0.0).unwrap();
    let beyond = earth.sight_ground(horizon_m + 10.0, 0.0).unwrap();
    assert!(before.sin_grazing > 0.0 && beyond.sin_grazing < 0.0);
}

#[test]
fn ground_distance_and_height_describe_the_same_point() {
    let earth = BentEarth::from_height(3_000.0);
    let sight = earth.sight_ground(80.0e3, 500.0).unwrap();
    assert!((earth.height_m(80.0e3, sight.elevation_rad) - 500.0).abs() < 1.0e-3);
    let along = earth.ground_distance_m(80.0e3, sight.elevation_rad);
    // Pythagoras over so short a stretch, less the shrinking of a ground arc
    // under a ray that runs above it.
    let flat = (80.0e3_f64.powi(2) - 2_500.0_f64.powi(2)).sqrt();
    assert!((along - flat).abs() < 25.0, "{along} against {flat}");
}

#[test]
fn slices_share_out_the_whole_beam_evenly_about_its_axis() {
    let cut = slices(3.0, 4.1);
    let total: f64 = cut.iter().map(|slice| slice.weight).sum();
    assert!((total - 1.0).abs() < 1.0e-12);
    let axis: f64 = cut.iter().map(|s| s.weight * s.elevation_rad).sum();
    assert!((axis.to_degrees() - 3.0).abs() < 1.0e-9);
    let step = cut[1].elevation_rad - cut[0].elevation_rad;
    assert!((step - slice_step_rad(4.1)).abs() < 1.0e-12);
}

#[test]
fn half_a_beamwidth_off_axis_costs_three_decibels_each_way() {
    assert!((two_way_response(2.05, 4.1, 0.0) - 0.25).abs() < 1.0e-12);
    assert_eq!(two_way_response(0.0, 4.1, 0.01), 1.0);
    assert!((two_way_response(40.0, 4.1, 0.01) - 1.0e-4).abs() < 1.0e-15);
}

#[test]
fn a_track_reaches_the_distance_and_side_it_was_sent_to() {
    let origin = home(0.0);
    for bearing_deg in [0.0, 90.0, 200.0, 315.0_f64] {
        let track = GroundTrack::from_bearing(&origin, bearing_deg.to_radians());
        let start = track.point(0.0, 12.0);
        assert!((start.lat_rad - origin.lat_rad).abs() < 1.0e-12);
        assert!((start.lon_rad - origin.lon_rad).abs() < 1.0e-12);
        let end = track.point(100.0e3, 12.0);
        assert_eq!(end.height_m, 12.0);
        // One mean radius stands for the ellipsoid's two, 0.3 % apart here.
        assert!((from_home_m(&end) / 100.0e3 - 1.0).abs() < 4.0e-3);
        let north = end.lat_rad - origin.lat_rad;
        let east = (end.lon_rad - origin.lon_rad) * origin.lat_rad.cos();
        let off = (east.atan2(north).to_degrees() - bearing_deg + 180.0).rem_euclid(360.0) - 180.0;
        assert!(off.abs() < 0.5, "{bearing_deg}: {off}");
    }
}
