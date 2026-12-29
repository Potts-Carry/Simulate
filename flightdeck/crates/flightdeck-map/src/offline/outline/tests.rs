use great_circle::{LatLon, Sphere};

use super::super::plan::Place;
use super::Line;

const NEWARK: [f64; 2] = [40.6925, -74.1687];
const BOSTON: [f64; 2] = [42.3656, -71.0096];

fn route(places: &[[f64; 2]], airports: &[[f64; 2]]) -> Place {
    Place::Route {
        places: places.to_vec(),
        airports: airports.to_vec(),
    }
}

/// Even-odd over all rings: inside a hole is outside.
fn covers(edge: &[Vec<Line>], [lat, lon]: [f64; 2]) -> bool {
    let mut is_inside = false;
    for ring in edge.iter().flatten() {
        for pair in ring.windows(2) {
            let ([x1, y1], [x2, y2]) = (pair[0], pair[1]);
            if (y1 > lat) != (y2 > lat) && lon < x1 + (lat - y1) / (y2 - y1) * (x2 - x1) {
                is_inside = !is_inside;
            }
        }
    }
    is_inside
}

#[test]
fn a_corridor_is_one_piece_as_wide_as_the_files_that_are_kept() {
    let via = [41.2, -73.1];
    let place = route(&[NEWARK, via, BOSTON], &[NEWARK, BOSTON]);
    let outline = place.outline().edge;
    assert_eq!((outline.len(), outline[0].len()), (1, 1));
    assert_eq!(outline[0][0].first(), outline[0][0].last());

    let from = LatLon::new(41.2, -73.1);
    let course = from.initial_bearing_deg(LatLon::new(BOSTON[0], BOSTON[1]));
    let on_leg = Sphere::EARTH.destination(from, course, 40.0 * 1852.0);
    for side in [-90.0, 90.0] {
        let beside = |nm: f64| {
            let place = Sphere::EARTH.destination(on_leg, course + side, nm * 1852.0);
            [place.lat_deg, place.lon_deg]
        };
        assert!(covers(&outline, beside(24.0)) && !covers(&outline, beside(26.0)));
    }
    // South-west of the first airport, away from the route.
    let behind = |nm: f64| {
        let place =
            Sphere::EARTH.destination(LatLon::new(NEWARK[0], NEWARK[1]), 225.0, nm * 1852.0);
        [place.lat_deg, place.lon_deg]
    };
    assert!(covers(&outline, behind(49.0)) && !covers(&outline, behind(51.0)));
}

#[test]
fn a_long_leg_follows_the_great_circle() {
    let place = route(&[[40.6, -73.8], [33.9, -118.4]], &[]);
    let path = place.outline().path;
    for (end, [lon, lat]) in [
        (path[0], [-73.8, 40.6]),
        (path[path.len() - 1], [-118.4, 33.9]),
    ] {
        assert!((end[0] - lon).abs() < 1e-9 && (end[1] - lat).abs() < 1e-9);
    }
    let highest = path.iter().fold(0.0, |high: f64, [_, lat]| high.max(*lat));
    let middle = great_circle::Arc::between(LatLon::new(40.6, -73.8), LatLon::new(33.9, -118.4));
    let middle = middle.at(middle.length_rad() / 2.0);
    let outline = place.outline().edge;
    assert!(covers(&outline, [middle.lat_deg, middle.lon_deg]));
    assert!(path.iter().all(|[lon, lat]| covers(&outline, [*lat, *lon])));
    assert!(highest > 40.7, "{highest}");
    // Half-way on a straight line through the same two places.
    assert!(!covers(&outline, [37.25, -96.1]));
}

#[test]
fn a_round_trip_leaves_its_middle_out() {
    let corners = [[40.0, -100.0], [44.0, -100.0], [44.0, -94.0], [40.0, -94.0]];
    let there_and_back: Vec<_> = corners.iter().chain(&corners[..1]).copied().collect();
    let outline = route(&there_and_back, &corners[..1]).outline().edge;
    assert_eq!((outline.len(), outline[0].len()), (1, 2));
    assert!(!covers(&outline, [42.0, -97.0]));
}

#[test]
fn a_route_over_the_date_line_stays_in_one_piece() {
    let outline = route(&[[-17.8, 177.4], [-14.3, -170.7]], &[])
        .outline()
        .edge;
    assert_eq!(outline.len(), 1);
    let lons: Vec<f64> = outline[0][0].iter().map(|[lon, _]| *lon).collect();
    let (west, east) = lons.iter().fold((f64::MAX, f64::MIN), |(w, e), lon| {
        (w.min(*lon), e.max(*lon))
    });
    assert!(west > 176.0 && east < 190.5, "{west} to {east}");
}

#[test]
fn neighbouring_states_have_one_outline_and_alaska_two() {
    let named = |area: &str| Place::Named { area: area.into() };
    assert_eq!(named("us-northeast").outline().edge.len(), 1);
    assert_eq!(named("us-ak").outline().edge.len(), 2);
    assert!(named("nowhere").outline().edge.is_empty());
}

#[test]
fn a_place_without_a_route_is_a_circle() {
    let around = Place::Around {
        centre: NEWARK,
        radius_nm: 100.0,
    };
    let outline = around.outline().edge;
    assert!(covers(&outline, NEWARK) && !covers(&outline, BOSTON));
    assert!(route(&[], &[]).outline().edge.is_empty());
    assert_eq!(route(&[NEWARK, NEWARK], &[]).outline().edge.len(), 1);
}
