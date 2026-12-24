use sim_spacetime::{SimInstant, TICKS_PER_SECOND};

use super::marker::{Marker, MarkerKind};
use super::*;
use crate::stage::{NM, at};

fn ndb() -> &'static Ndb {
    let strong = |ndb: &&Ndb| ndb.reach_nm >= 50.0;
    catalog::beacons().ndbs.iter().find(strong).unwrap()
}

/// Mean and spread, degrees, of the bearing found over two minutes at a place off `ndb`.
fn bearings(mut listener: Listener, khz: u32) -> Option<(f64, f64)> {
    let mut found = Vec::new();
    for second in 0..120 {
        listener.at = SimInstant::from_ticks_u128(u128::from(second * TICKS_PER_SECOND));
        found.push(direction(khz, &listener)?.relative_bearing_rad.to_degrees());
    }
    let count = found.len() as f64;
    let mean = found.iter().sum::<f64>() / count;
    let spread = (found.iter().map(|b| (b - mean).powi(2)).sum::<f64>() / count).sqrt();
    Some((mean, spread))
}

#[test]
fn the_needle_points_to_the_beacon_and_wanders_as_it_fades() {
    let ndb = ndb();
    // West of the beacon, heading north: it lies off the right wing.
    let west = |of_range: f64| at(&ndb.site, 270.0, [of_range * ndb.reach_nm * NM, 0.0, 600.0]);
    let (near, near_spread) = bearings(west(0.2), ndb.khz).unwrap();
    assert!((near - 90.0).abs() < 1.0, "{near:.1}");
    let (_, edge_spread) = bearings(west(1.0), ndb.khz).unwrap();
    assert!(near_spread < 0.6 && edge_spread > 3.0 * near_spread);
    assert!(edge_spread < 5.0, "{edge_spread:.1}");
    assert_eq!(
        direction(ndb.khz, &west(3.5)).map(|heard| heard.ident == ndb.ident),
        None
    );
}

#[test]
fn a_search_finds_the_strongest_beacon() {
    let ndb = ndb();
    let near = at(&ndb.site, 270.0, [2_000.0, 0.0, 600.0]);
    assert_eq!(seek_ndb(&near), Some(ndb.khz));
    let mid_atlantic = at(&Site::new(40.0, -45.0, 0.0), 0.0, [0.0, 0.0, 600.0]);
    assert_eq!(seek_ndb(&mid_atlantic), None);
}

/// Loops tilted `bank` see the tangent of the bearing stretched by one over its cosine.
#[test]
fn a_bank_dips_the_needle_toward_the_wing() {
    let ndb = ndb();
    let mut banked = at(&ndb.site, 225.0, [0.1 * ndb.reach_nm * NM, 0.0, 600.0]);
    let (level, _) = bearings(banked, ndb.khz).unwrap();
    assert!((level - 45.0).abs() < 1.0, "{level:.1}");
    banked.roll_rad = 40.0_f64.to_radians();
    let (dipped, _) = bearings(banked, ndb.khz).unwrap();
    let by_hand = (1.0 / 40.0_f64.to_radians().cos()).atan().to_degrees();
    assert!(
        (dipped - by_hand).abs() < 1.0,
        "{dipped:.1} for {by_hand:.1}"
    );
}

fn outer() -> &'static Marker {
    let usual = |m: &&Marker| m.kind == MarkerKind::Outer && m.path_height_m > 300.0;
    catalog::beacons().markers.iter().find(usual).unwrap()
}

fn over(marker: &Marker, along: f64, across: f64, up: f64) -> bool {
    let course = marker.true_course_rad.to_degrees();
    marker.heard(&at(&marker.site, course, [along, across, up]))
}

/// Annex 10, 3.1.7.3.1: an outer marker covers 600 m of the glide path.
#[test]
fn an_outer_marker_covers_600_metres_of_the_glide_path() {
    let marker = outer();
    let path = marker.path_height_m;
    assert!(over(marker, 295.0, 0.0, path) && over(marker, -295.0, 0.0, path));
    assert!(!over(marker, 305.0, 0.0, path) && !over(marker, -305.0, 0.0, path));
    assert!(over(marker, 0.0, 500.0, path) && !over(marker, 0.0, 540.0, path));
    // Twice as high the field overhead has fallen to the threshold.
    assert!(over(marker, 0.0, 0.0, 1.95 * path));
    assert!(!over(marker, 0.0, 0.0, 2.05 * path));
}

#[test]
fn the_blue_lamp_flashes_twice_a_second_over_it() {
    let marker = outer();
    let course = marker.true_course_rad.to_degrees();
    let mut listener = at(&marker.site, course, [0.0, 0.0, marker.path_height_m]);
    let mut lit = Vec::new();
    for step in 0..120_u64 {
        listener.at = SimInstant::from_ticks_u128(u128::from(step * TICKS_PER_SECOND / 60));
        let now = lamps(&listener);
        assert!(!now.middle && !now.inner);
        lit.push(now.outer);
    }
    let onsets = lit.windows(2).filter(|pair| !pair[0] && pair[1]).count();
    assert_eq!(
        onsets, 3,
        "four dashes in two seconds, the first already on"
    );
    assert_eq!(
        lamps(&at(&marker.site, course, [5_000.0, 0.0, 400.0])),
        MarkerLamps::default()
    );
}

#[test]
fn replies_come_on_the_published_channels() {
    // 17X, 63Y would be unpaired, 70X, 126X and 113Y.
    for (khz, mhz) in [
        (108_000, 978.0),
        (111_400, 1_012.0),
        (112_300, 1_157.0),
        (117_900, 1_213.0),
        (116_650, 1_074.0),
        (108_050, 1_104.0),
    ] {
        assert_eq!(reply_hz(khz), mhz * 1.0e6, "{khz}");
    }
}
