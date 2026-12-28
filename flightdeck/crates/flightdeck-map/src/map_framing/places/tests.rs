use super::{PlacesFraming, frame_places};
use crate::map_framing::MapView;

const NEWARK: [f64; 2] = [40.6925, -74.1687];
const BOSTON: [f64; 2] = [42.3629, -71.0064];

fn framing(places: &[[f64; 2]]) -> PlacesFraming {
    PlacesFraming {
        places: places.to_vec(),
        width_points: 834.0,
        height_points: 1194.0,
        covered_top_points: 120.0,
        covered_bottom_points: 420.0,
        map_bearing_deg: 0.0,
        now: None,
    }
}

/// Where a place is drawn, right of and below the middle of the map, in points. Written out here so
/// that it does not share an error with the code under test.
fn drawn(view: &MapView, bearing_deg: f64, [lat, lon]: [f64; 2]) -> (f64, f64) {
    let size = 512.0 * 2.0_f64.powf(view.zoom);
    let north = |lat: f64| {
        (std::f64::consts::FRAC_PI_4 + lat.to_radians() / 2.0)
            .tan()
            .ln()
            / std::f64::consts::TAU
    };
    let mut east = (lon - view.longitude_deg) / 360.0;
    east -= east.round();
    let (x, y) = (east * size, (north(view.latitude_deg) - north(lat)) * size);
    let (sin, cos) = bearing_deg.to_radians().sin_cos();
    (x * cos + y * sin, y * cos - x * sin)
}

#[test]
fn places_fill_the_free_part_of_the_map_whatever_way_it_is_turned() {
    for bearing in [0.0, 47.0, 180.0, 290.0] {
        let framing = PlacesFraming {
            map_bearing_deg: bearing,
            ..framing(&[NEWARK, BOSTON])
        };
        let view = frame_places(&framing).unwrap();
        let (a, b) = (drawn(&view, bearing, NEWARK), drawn(&view, bearing, BOSTON));
        // Its middle stands in the middle of the free part, from 120 points below the top to 420
        // points above the bottom.
        assert!(((a.0 + b.0) / 2.0).abs() < 1.0, "{bearing}: {a:?} {b:?}");
        assert!(
            ((a.1 + b.1) / 2.0 + 150.0).abs() < 1.0,
            "{bearing}: {a:?} {b:?}"
        );
        let filled = ((a.0 - b.0).abs() / 834.0).max((a.1 - b.1).abs() / 654.0);
        assert!((filled - 0.7).abs() < 0.01, "{bearing}: fills {filled}");
    }
}

#[test]
fn a_route_across_180_degrees_stays_in_one_piece() {
    let view = frame_places(&framing(&[[35.8, 140.4], [21.3, -157.9]])).unwrap();
    assert!(
        view.longitude_deg > 165.0 || view.longitude_deg < -165.0,
        "{view:?}"
    );
    assert!(view.zoom > 2.0, "{view:?}");
}

#[test]
fn a_single_airport_is_shown_with_what_is_around_it() {
    let view = frame_places(&framing(&[NEWARK])).unwrap();
    assert!((view.zoom - 11.0).abs() < 1e-9);
}

#[test]
fn the_map_stays_when_it_shows_the_places_well_enough() {
    let best = frame_places(&framing(&[NEWARK, BOSTON])).unwrap();
    let seen_from = |now: MapView| {
        frame_places(&PlacesFraming {
            now: Some(now),
            ..framing(&[NEWARK, BOSTON])
        })
    };
    assert_eq!(seen_from(best), None, "the best view");
    assert_eq!(
        seen_from(MapView {
            zoom: best.zoom - 1.5,
            ..best
        }),
        None,
        "a little farther out"
    );
    assert_eq!(
        seen_from(MapView {
            zoom: best.zoom - 3.0,
            ..best
        }),
        Some(best),
        "too small to read"
    );
    assert_eq!(
        seen_from(MapView {
            zoom: best.zoom + 1.5,
            ..best
        }),
        Some(best),
        "too close to see both"
    );
    for (north_deg, what) in [
        (2.0, "one of them under the sheet"),
        (-1.2, "under the controls"),
    ] {
        assert_eq!(
            seen_from(MapView {
                latitude_deg: best.latitude_deg + north_deg,
                ..best
            }),
            Some(best),
            "{what}"
        );
    }
}

#[test]
fn nothing_to_show_and_nowhere_to_show_it_move_nothing() {
    assert_eq!(frame_places(&framing(&[])), None);
    assert_eq!(frame_places(&framing(&[[f64::NAN, 0.0]])), None);
    let covered = PlacesFraming {
        covered_bottom_points: 1200.0,
        ..framing(&[NEWARK])
    };
    assert_eq!(frame_places(&covered), None);
}
