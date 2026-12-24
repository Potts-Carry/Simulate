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
    let place = at(&marker.site, course, [along, across, up]);
    marker.heard(&place, MarkerSensitivity::Low)
}

/// Two markers of one approach, the one of the kind `first` before the other.
fn approach(first: MarkerKind, then: MarkerKind) -> [&'static Marker; 2] {
    let all = &catalog::beacons().markers;
    let of_kind = |kind| all.iter().filter(move |marker| marker.kind == kind);
    of_kind(first)
        .find_map(|one| {
            let other = of_kind(then).find(|other| {
                (other.true_course_rad - one.true_course_rad).abs() < 1.0e-3
                    && other.site.origin.distance(one.site.origin) < 15_000.0
            })?;
            Some([one, other])
        })
        .unwrap()
}

/// Where a flight down the glide path begins and ceases to hear each of `markers`, metres
/// past the first.
fn heard_from_to(markers: [&Marker; 2], sensitivity: MarkerSensitivity) -> [[f64; 2]; 2] {
    let [one, other] = markers;
    let apart_m = one.site.origin.distance(other.site.origin);
    let course = one.true_course_rad.to_degrees();
    let sinking = (other.path_height_m - one.path_height_m) / apart_m;
    markers.map(|marker| {
        let mut heard = (-1_500..(apart_m as i32 + 1_500))
            .map(f64::from)
            .filter(|along| {
                let up = one.path_height_m + sinking * along;
                marker.heard(&at(&one.site, course, [*along, 0.0, up]), sensitivity)
            });
        let from = heard.next().unwrap();
        [from, heard.next_back().unwrap()]
    })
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

/// Olathe, Kansas: a localizer and an outer marker lead to runway 36, but no glide slope. The
/// marker is 5.33 miles before the threshold, where a path of 3 degrees is 518 m up, and is
/// heard to twice that height.
#[test]
fn an_outer_marker_sounds_without_a_glide_slope() {
    let marker = Site::new(38.753_123, -94.736_847, 336.0);
    let over = |up: f64| {
        let above = at(&marker, 0.0, [0.0, 0.0, up]);
        lamps(&above, MarkerSensitivity::Low).outer
    };
    assert!(over(518.0) && over(1_020.0) && !over(1_050.0));
}

#[test]
fn high_sensitivity_hears_every_marker_longer_and_in_the_same_order() {
    use MarkerKind::{Inner, Middle, Outer};
    for (first, then) in [(Outer, Middle), (Middle, Inner)] {
        let markers = approach(first, then);
        let low = heard_from_to(markers, MarkerSensitivity::Low);
        let high = heard_from_to(markers, MarkerSensitivity::High);
        for ([low_from, low_to], [high_from, high_to]) in low.into_iter().zip(high) {
            assert!(high_from < low_from && high_to > low_to, "{low:?} {high:?}");
        }
        for [[_, first_to], [then_from, _]] in [low, high] {
            assert!(first_to < then_from, "{first:?} before {then:?}");
        }
    }
}

/// A third of the field reaches out to the root of 1 + log2(3) times as far: 482 m where low
/// sensitivity has 300.
#[test]
fn high_sensitivity_lights_the_lamp_for_a_third_of_the_field() {
    let marker = outer();
    let course = marker.true_course_rad.to_degrees();
    let lit = |along: f64, sensitivity| {
        let place = [along, 0.0, marker.path_height_m];
        lamps(&at(&marker.site, course, place), sensitivity).outer
    };
    for before in [-475.0, 475.0] {
        assert!(lit(before, MarkerSensitivity::High));
        assert!(!lit(before, MarkerSensitivity::Low));
    }
    assert!(!lit(-490.0, MarkerSensitivity::High) && !lit(490.0, MarkerSensitivity::High));
}

#[test]
fn the_blue_lamp_flashes_twice_a_second_over_it() {
    let marker = outer();
    let course = marker.true_course_rad.to_degrees();
    let mut listener = at(&marker.site, course, [0.0, 0.0, marker.path_height_m]);
    let mut lit = Vec::new();
    for step in 0..120_u64 {
        listener.at = SimInstant::from_ticks_u128(u128::from(step * TICKS_PER_SECOND / 60));
        let now = lamps(&listener, MarkerSensitivity::Low);
        assert!(!now.middle && !now.inner);
        lit.push(now.outer);
    }
    let onsets = lit.windows(2).filter(|pair| !pair[0] && pair[1]).count();
    assert_eq!(
        onsets, 3,
        "four dashes in two seconds, the first already on"
    );
    assert_eq!(
        lamps(
            &at(&marker.site, course, [5_000.0, 0.0, 400.0]),
            MarkerSensitivity::High
        ),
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
