use super::{PlacesFraming, frame_places};
use crate::map_framing::{MapPose, MapView};

const NEWARK: [f64; 2] = [40.6925, -74.1687];
const BOSTON: [f64; 2] = [42.3629, -71.0064];
const BEIJING: [f64; 2] = [40.0799, 116.6031];
const SOUTH_POLE: [f64; 2] = [-90.0, 0.0];
const HONOLULU: [f64; 2] = [21.3187, -157.9225];
const NARITA: [f64; 2] = [35.7647, 140.3864];
const DENVER: [f64; 2] = [39.8617, -104.6732];
const SANTIAGO: [f64; 2] = [-33.393, -70.7858];

/// An iPad held upright, with the plan open.
fn upright(places: &[[f64; 2]]) -> PlacesFraming {
    PlacesFraming {
        places: places.to_vec(),
        width_points: 834.0,
        height_points: 1194.0,
        covered_top_points: 120.0,
        covered_bottom_points: 420.0,
        covered_left_points: 0.0,
        covered_right_points: 0.0,
        now: None,
    }
}

/// An open iPhone Duo, with the plan at its left side. What is left of the map is no wider than high.
fn beside_plan(places: &[[f64; 2]]) -> PlacesFraming {
    PlacesFraming {
        width_points: 951.0,
        height_points: 669.0,
        covered_bottom_points: 40.0,
        covered_left_points: 409.0,
        ..upright(places)
    }
}

/// An iPad held sideways, with the plan open.
fn sideways(places: &[[f64; 2]]) -> PlacesFraming {
    PlacesFraming {
        width_points: 1194.0,
        height_points: 834.0,
        ..upright(places)
    }
}

fn pose(view: &MapView) -> MapPose {
    MapPose {
        latitude_deg: view.latitude_deg,
        longitude_deg: view.longitude_deg,
        zoom: view.zoom,
        bearing_deg: 0.0,
        pitch_deg: 0.0,
    }
}

/// Where a place is drawn, right of and below the place the map looks at, in points; `None` behind
/// the globe. It turns the globe under the eye, as the renderer does, and so shares no step with
/// the code under test.
fn drawn(view: &MapPose, map_height: f64, [lat, lon]: [f64; 2]) -> Option<(f64, f64)> {
    let turn = |(a, b): (f64, f64), deg: f64| {
        let (sin, cos) = deg.to_radians().sin_cos();
        (a * cos - b * sin, a * sin + b * cos)
    };
    let radius = 512.0 * 2.0_f64.powf(view.zoom)
        / std::f64::consts::TAU
        / view.latitude_deg.abs().min(85.051).to_radians().cos();
    let distance = 1.5 * map_height;
    let (lat, lon) = (lat.to_radians(), (lon - view.longitude_deg).to_radians());
    let (x, y, z) = (
        radius * lat.cos() * lon.sin(),
        radius * lat.sin(),
        radius * lat.cos() * lon.cos(),
    );
    let (y, z) = turn((y, z), view.latitude_deg);
    let (x, y) = turn((x, y), view.bearing_deg);
    let (y, z) = turn((y, z - radius), -view.pitch_deg);
    let (_, eye) = turn((0.0, -radius), -view.pitch_deg);
    let depth = distance - z;
    // In front of the edge when nearer than the tangent from the eye to the globe.
    let to_middle = distance - eye;
    let sideways = turn((0.0, -radius), -view.pitch_deg).0;
    let tangent = to_middle * to_middle + sideways * sideways - radius * radius;
    (x * x + y * y + depth * depth < tangent)
        .then_some((x * distance / depth, -y * distance / depth))
}

/// The places as parts of the free half width and height from the middle of the free map.
fn in_free_map(framing: &PlacesFraming, view: &MapPose, places: &[[f64; 2]]) -> Vec<(f64, f64)> {
    let free_height =
        framing.height_points - framing.covered_top_points - framing.covered_bottom_points;
    let free_width =
        framing.width_points - framing.covered_left_points - framing.covered_right_points;
    places
        .iter()
        .map(|place| {
            let (right, down) = drawn(view, framing.height_points, *place).expect("in sight");
            (right / free_width * 2.0, down / free_height * 2.0)
        })
        .collect()
}

fn reach(drawn: &[(f64, f64)]) -> f64 {
    drawn
        .iter()
        .flat_map(|(x, y)| [x.abs(), y.abs()])
        .fold(0.0, f64::max)
}

#[test]
fn places_fill_the_free_part_of_the_map() {
    let places = [NEWARK, BOSTON];
    for framing in [upright(&places), sideways(&places), beside_plan(&places)] {
        let view = frame_places(&framing).unwrap();
        let seen = in_free_map(&framing, &pose(&view), &[NEWARK, BOSTON]);
        assert!((reach(&seen) - 0.7).abs() < 0.01, "{view:?} {seen:?}");
        let middle = (seen[0].0 + seen[1].0, seen[0].1 + seen[1].1);
        assert!(middle.0.abs() < 0.01 && middle.1.abs() < 0.01, "{seen:?}");
    }
}

#[test]
fn a_route_over_the_pole_is_seen_from_end_to_end() {
    let route = [BOSTON, BEIJING];
    for framing in [upright(&route), sideways(&route)] {
        let view = frame_places(&framing).unwrap();
        // The way over the pole, which leaves the box around its ends.
        let way = [
            BOSTON,
            [60.0, -73.0],
            [84.0, -100.0],
            [84.0, 140.0],
            [60.0, 118.0],
            BEIJING,
        ];
        let seen = in_free_map(&framing, &pose(&view), &way);
        assert!(reach(&seen) < 0.9, "{view:?} {seen:?}");
        assert!(reach(&seen) > 0.5, "too small: {view:?} {seen:?}");
    }
}

#[test]
fn a_leg_to_the_other_end_of_the_world_is_seen_from_end_to_end() {
    let route = [BEIJING, SOUTH_POLE];
    for framing in [upright(&route), sideways(&route)] {
        let view = frame_places(&framing).unwrap();
        let seen = in_free_map(&framing, &pose(&view), &route);
        assert!(reach(&seen) < 0.9, "{view:?} {seen:?}");
        assert!(seen[0].1 < 0.0 && seen[1].1 > 0.0, "north is up: {seen:?}");
    }
}

#[test]
fn a_route_too_long_for_one_side_of_the_globe_shows_its_end() {
    for framing in [upright, sideways] {
        let end = frame_places(&framing(&[BEIJING, SOUTH_POLE])).unwrap();
        let all = frame_places(&framing(&[NEWARK, BOSTON, BEIJING, SOUTH_POLE])).unwrap();
        assert_eq!(all, end);
        let farther = frame_places(&framing(&[BOSTON, BEIJING, SOUTH_POLE, SANTIAGO])).unwrap();
        let seen = in_free_map(&framing(&[]), &pose(&farther), &[SOUTH_POLE, SANTIAGO]);
        assert!(reach(&seen) < 0.9, "{farther:?} {seen:?}");
    }
    let perth = [-31.94, 115.967];
    let opposite = frame_places(&upright(&[BOSTON, [-42.0, 109.0], perth])).unwrap();
    let seen = in_free_map(&upright(&[]), &pose(&opposite), &[[-42.0, 109.0], perth]);
    assert!(reach(&seen) < 0.9, "{opposite:?} {seen:?}");
}

#[test]
fn a_route_around_the_globe_does_not_make_it_small() {
    let route = [SOUTH_POLE, DENVER, BEIJING, SOUTH_POLE, DENVER, BEIJING];
    let above_keyboard = PlacesFraming {
        covered_bottom_points: 800.0,
        ..upright(&route)
    };
    for framing in [upright(&route), sideways(&route), above_keyboard] {
        let view = frame_places(&framing).unwrap();
        let last_leg = PlacesFraming {
            places: vec![DENVER, BEIJING],
            ..framing.clone()
        };
        assert_eq!(Some(view), frame_places(&last_leg));
        let seen = in_free_map(&framing, &pose(&view), &[DENVER, BEIJING]);
        assert!(reach(&seen) > 0.6, "{view:?} {seen:?}");
        let up_to_the_pole = PlacesFraming {
            places: vec![BEIJING, SOUTH_POLE, DENVER],
            ..framing.clone()
        };
        let south = PlacesFraming {
            places: vec![SOUTH_POLE, DENVER],
            ..framing.clone()
        };
        assert_eq!(frame_places(&up_to_the_pole), frame_places(&south));
    }
}

#[test]
fn of_a_leg_too_long_for_one_side_of_the_globe_the_end_is_seen() {
    let buenos_aires = [-34.822, -58.536];
    for framing in [upright, sideways] {
        let framing = framing(&[BEIJING, buenos_aires]);
        let view = frame_places(&framing).unwrap();
        let end = in_free_map(&framing, &pose(&view), &[buenos_aires]);
        assert!(reach(&end) < 0.75, "{view:?} {end:?}");
        assert!(
            view.zoom < 4.0,
            "the leg is seen, not the airport: {view:?}"
        );
    }
}

#[test]
fn a_leg_between_any_two_places_is_seen_from_end_to_end() {
    let latitudes = [-90.0, -84.0, -55.0, -10.0, 0.0, 33.0, 71.0, 88.0, 90.0];
    for from in latitudes {
        for to in latitudes {
            for east in [0.3, 25.0, 90.0, 150.0, 179.0, -60.0] {
                let ends = [[from, 170.0], [to, 170.0 + east]];
                let apart = great_circle::LatLon::new(from, 0.0)
                    .central_angle_rad(great_circle::LatLon::new(to, east))
                    .to_degrees();
                if !(0.1..150.0).contains(&apart) {
                    continue;
                }
                for framing in [upright(&ends), sideways(&ends)] {
                    let view = frame_places(&framing).unwrap();
                    let seen = in_free_map(&framing, &pose(&view), &ends);
                    assert!(reach(&seen) < 0.75, "{ends:?} {view:?} {seen:?}");
                }
            }
        }
    }
}

#[test]
fn a_route_across_180_degrees_stays_in_one_piece() {
    let view = frame_places(&upright(&[NARITA, HONOLULU])).unwrap();
    assert!(view.longitude_deg.abs() > 165.0, "{view:?}");
    let seen = in_free_map(&upright(&[]), &pose(&view), &[NARITA, HONOLULU]);
    assert!(reach(&seen) < 0.71, "{seen:?}");
}

#[test]
fn a_single_airport_is_shown_with_what_is_around_it() {
    for place in [NEWARK, SOUTH_POLE] {
        let view = frame_places(&upright(&[place])).unwrap();
        assert!((view.zoom - 11.0).abs() < 1e-9, "{view:?}");
    }
}

#[test]
fn the_map_stays_when_it_shows_the_places_well_enough() {
    let best = frame_places(&upright(&[NEWARK, BOSTON])).unwrap();
    let seen_from = |now: MapPose| {
        frame_places(&PlacesFraming {
            now: Some(now),
            ..upright(&[NEWARK, BOSTON])
        })
    };
    let now = pose(&best);
    let farther = |zooms: f64| MapPose {
        zoom: now.zoom - zooms,
        ..now
    };
    assert_eq!(seen_from(now), None, "the best view");
    assert_eq!(seen_from(farther(1.5)), None, "a little farther out");
    assert_eq!(seen_from(farther(3.0)), Some(best), "too small to read");
    assert_eq!(seen_from(farther(-1.5)), Some(best), "too close");
    for (north_deg, what) in [(2.4, "under the sheet"), (-2.0, "under the controls")] {
        let moved = MapPose {
            latitude_deg: now.latitude_deg + north_deg,
            ..now
        };
        assert_eq!(seen_from(moved), Some(best), "one of them {what}");
    }
}

#[test]
fn a_map_that_is_turned_or_leans_stays_only_when_it_shows_the_places() {
    let framing = upright(&[NEWARK, BOSTON]);
    let best = frame_places(&framing).unwrap();
    for bearing_deg in [47.0, 180.0, 290.0] {
        for pitch_deg in [0.0, 30.0, 60.0] {
            for closer in [-1.0, 0.0, 0.4, 0.8] {
                let now = MapPose {
                    bearing_deg,
                    pitch_deg,
                    zoom: best.zoom + closer,
                    ..pose(&best)
                };
                let is_seen = [NEWARK, BOSTON]
                    .iter()
                    .all(|place| drawn(&now, framing.height_points, *place).is_some())
                    && reach(&in_free_map(&framing, &now, &[NEWARK, BOSTON])) <= 0.9;
                let stays = frame_places(&PlacesFraming {
                    now: Some(now),
                    ..framing.clone()
                })
                .is_none();
                assert_eq!(stays, is_seen, "{now:?}");
            }
        }
    }
}

#[test]
fn nothing_to_show_and_nowhere_to_show_it_move_nothing() {
    assert_eq!(frame_places(&upright(&[])), None);
    assert_eq!(frame_places(&upright(&[[f64::NAN, 0.0]])), None);
    let covered = PlacesFraming {
        covered_bottom_points: 1200.0,
        ..upright(&[NEWARK])
    };
    assert_eq!(frame_places(&covered), None);
    let covered = PlacesFraming {
        covered_right_points: 542.0,
        ..beside_plan(&[NEWARK])
    };
    assert_eq!(frame_places(&covered), None);
}
