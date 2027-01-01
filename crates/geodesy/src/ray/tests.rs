use glam::DVec3;

use crate::{BodyEllipsoid, Geodetic};

const EARTH: BodyEllipsoid = BodyEllipsoid::WGS84;

#[test]
fn a_ray_straight_down_hits_the_place_below_and_straight_up_misses() {
    for (lat_deg, lon_deg) in [
        (40.6925, -74.1687),
        (-89.9, 10.0),
        (0.0, 180.0),
        (90.0, 0.0),
    ] {
        let place = Geodetic::from_degrees(lat_deg, lon_deg, 0.0);
        let above = Geodetic::from_degrees(lat_deg, lon_deg, 12_000.0);
        let origin = EARTH.geodetic_to_fixed(&above);
        let ground = EARTH.geodetic_to_fixed(&place);
        let hit = EARTH
            .first_hit(origin, ground - origin)
            .expect("ground below");
        assert!(
            (EARTH.geodetic_to_fixed(&hit) - ground).length() < 1e-6,
            "{hit:?}"
        );
        assert!(EARTH.first_hit(origin, origin - ground).is_none());
    }
}

#[test]
fn the_length_of_the_direction_does_not_move_the_hit() {
    let origin = DVec3::new(-2.0e7, 3.0e5, 1.0e6);
    let direction = DVec3::new(1.0, 0.01, -0.02);
    let near = EARTH.first_hit(origin, direction).expect("hit");
    let far = EARTH.first_hit(origin, direction * 1.0e6).expect("hit");
    let gap = EARTH.geodetic_to_fixed(&near) - EARTH.geodetic_to_fixed(&far);
    assert!(gap.length() < 1e-6);
    assert!(near.height_m.abs() < 1e-6);
    // The near side of the Earth, not the far one.
    assert!(EARTH.geodetic_to_fixed(&near).x < 0.0);
}

#[test]
fn a_ray_beside_the_earth_or_without_direction_has_no_crossing() {
    let beside = DVec3::new(-1.0e7, 0.0, EARTH.semi_minor_m() + 1.0);
    assert!(EARTH.line_crossings(beside, DVec3::X, 0.0).is_none());
    assert!(EARTH.line_crossings(beside, DVec3::X, 2.0).is_some());
    assert!(EARTH.line_crossings(beside, DVec3::ZERO, 0.0).is_none());
    assert!(EARTH.line_crossings(beside, DVec3::NAN, 0.0).is_none());
}

#[test]
fn from_inside_one_crossing_is_behind_and_the_ray_leaves_ahead() {
    let inside = DVec3::new(6.0e6, 0.0, 0.0);
    let [behind, ahead] = EARTH.line_crossings(inside, DVec3::X, 0.0).expect("inside");
    assert!((behind + EARTH.semi_major_m + 6.0e6).abs() < 1e-6);
    assert!((ahead - (EARTH.semi_major_m - 6.0e6)).abs() < 1e-6);
    let hit = EARTH.first_hit(inside, DVec3::X).expect("way out");
    assert!(hit.lat_deg().abs() < 1e-9 && hit.lon_deg().abs() < 1e-9);
}

#[test]
fn a_ray_in_the_frame_of_a_place_hits_that_place() {
    let anchor = Geodetic::from_degrees(64.1, -21.9, 0.0);
    // Looking down at 45 degrees from the south-west, over a place on the ground.
    let hit = EARTH
        .first_hit_from_enu(
            &anchor,
            DVec3::new(-700.0, -700.0, 989.95),
            DVec3::new(700.0, 700.0, -989.95),
        )
        .expect("hit");
    assert!((hit.lat_deg() - 64.1).abs() < 1e-9 && (hit.lon_deg() + 21.9).abs() < 1e-9);
}
