use super::*;
use crate::navlog::FlightPhase;

fn point(distance_nm: f64, at: (f64, f64), course_true_deg: f64) -> TrackPoint {
    TrackPoint {
        distance_nm,
        latitude_deg: at.0,
        longitude_deg: at.1,
        altitude_ft: 3_000.0,
        course_true_deg,
        at_unix: 0,
        phase: FlightPhase::Cruise,
    }
}

/// North along the equator's meridian for 10 NM, then east for 10 NM.
fn north_then_east() -> Vec<TrackPoint> {
    (0..=10)
        .map(|nm| point(f64::from(nm), (f64::from(nm) / 60.0, 0.0), 0.0))
        .chain((0..=10).map(|nm| {
            let part = f64::from(nm);
            point(10.0 + part, (10.0 / 60.0, part / 60.0), 90.0)
        }))
        .collect()
}

#[test]
fn the_path_comes_first_and_the_edge_of_the_corridor_is_looked_at() {
    let lanes = lanes(&north_then_east(), 4.0);
    assert_eq!(lanes[0].offset_nm, 0.0);
    assert!(lanes.iter().any(|lane| lane.offset_nm == -4.0));
    let widest = |only: bool| {
        lanes
            .iter()
            .filter(|lane| lane.is_restrictions_only == only)
            .map(|lane| lane.offset_nm)
            .fold(0.0, f64::max)
    };
    assert_eq!((widest(false), widest(true)), (4.0, RESTRICTION_RANGE_NM));
}

#[test]
fn nothing_fits_between_two_lanes() {
    for half_width_nm in [0.0, 1.0, 3.3, 10.0, 15.0] {
        let mut offsets: Vec<f64> = lanes(&north_then_east(), half_width_nm)
            .iter()
            .map(|lane| lane.offset_nm)
            .collect();
        offsets.sort_by(f64::total_cmp);
        assert!(
            offsets
                .windows(2)
                .all(|pair| pair[1] - pair[0] <= LANE_GAP_NM + 1e-9),
            "{half_width_nm}: {offsets:?}"
        );
    }
}

#[test]
fn a_positive_offset_is_to_the_right() {
    let lanes = lanes(&north_then_east(), 4.0);
    let right = lanes.iter().find(|lane| lane.offset_nm == 4.0).unwrap();
    // Northbound the right is east, eastbound it is south.
    assert!((right.samples[2].lon_deg * 60.0 - 4.0).abs() < 0.01);
    let last = right.samples.last().unwrap();
    assert!((last.lat_deg * 60.0 - 6.0).abs() < 0.01, "{last:?}");
}

#[test]
fn the_outside_of_a_turn_is_covered() {
    let lanes = lanes(&north_then_east(), 4.0);
    let left = lanes.iter().find(|lane| lane.offset_nm == -4.0).unwrap();
    // The corner of the turn seen from the outside, north-west of the fix.
    let nearest = left
        .samples
        .iter()
        .map(|s| (s.lat_deg * 60.0 - 12.8).hypot(s.lon_deg * 60.0 + 2.8))
        .fold(f64::INFINITY, f64::min);
    assert!(nearest < LANE_GAP_NM, "{nearest}");
}

#[test]
fn distances_to_the_side_are_worded_for_the_pilot() {
    assert_eq!(Abeam::from_offset(0.0), None);
    let left = Abeam::from_offset(-7.4).unwrap();
    assert_eq!(left.words(), "7 NM left of the path");
    let near = Abeam::from_offset(0.5).unwrap();
    assert_eq!(near.words(), "1 NM right of the path");
}
