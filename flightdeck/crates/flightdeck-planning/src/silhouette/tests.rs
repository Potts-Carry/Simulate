use super::*;

const SEA: Ground<'static> = Ground::new(&[], 0.0);

fn slab(start_nm: f64, end_nm: f64, floor_ft: f64, ceiling_ft: f64, ground: &Ground<'_>) -> Slab {
    let stops = ground.stops(start_nm, end_nm).map(|distance_nm| Stop {
        distance_nm,
        floor_ft,
        ceiling_ft,
    });
    Slab::above_ground(stops, ground)
}

fn edge(points: &[ProfilePoint]) -> Vec<(f64, f64)> {
    points
        .iter()
        .map(|point| (point.distance_nm, point.altitude_ft))
        .collect()
}

/// A hill of 2,000 ft in the middle of a plain at 500 ft.
fn hill() -> Vec<TerrainSample> {
    (0..=20)
        .map(|nm| TerrainSample {
            distance_nm: f64::from(nm),
            elevation_ft: if nm == 10 { 2_000.0 } else { 500.0 },
            corridor_ft: 2_500.0,
        })
        .collect()
}

#[test]
fn shelves_of_one_airspace_are_one_stepped_shape() {
    let shapes = outlines(&[
        slab(0.0, 5.0, 3_000.0, 7_000.0, &SEA),
        slab(5.0, 9.0, 1_800.0, 7_000.0, &SEA),
        slab(9.0, 14.0, 0.0, 7_000.0, &SEA),
    ]);
    assert_eq!(shapes.len(), 1);
    assert_eq!(edge(&shapes[0].ceiling), [(0.0, 7_000.0), (14.0, 7_000.0)]);
    assert_eq!(
        edge(&shapes[0].floor),
        [
            (0.0, 3_000.0),
            (5.0, 3_000.0),
            (5.0, 1_800.0),
            (9.0, 1_800.0),
            (9.0, 0.0),
            (14.0, 0.0)
        ]
    );
}

#[test]
fn parts_beside_the_path_lower_the_floor_only_where_they_are() {
    let shapes = outlines(&[
        slab(0.0, 10.0, 3_000.0, 7_000.0, &SEA),
        slab(4.0, 6.0, 1_500.0, 7_000.0, &SEA),
    ]);
    assert_eq!(shapes.len(), 1);
    assert_eq!(shapes[0].floor.len(), 6);
    assert_eq!(edge(&shapes[0].floor)[2], (4.0, 1_500.0));
}

#[test]
fn leaving_and_entering_again_makes_two_shapes() {
    let shapes = outlines(&[
        slab(0.0, 3.0, 0.0, 2_500.0, &SEA),
        slab(6.0, 9.0, 0.0, 2_500.0, &SEA),
    ]);
    assert_eq!(shapes.len(), 2);
    assert_eq!(edge(&shapes[1].ceiling), [(6.0, 2_500.0), (9.0, 2_500.0)]);
}

#[test]
fn nothing_is_drawn_below_the_ground() {
    let terrain = hill();
    let ground = Ground::new(&terrain, 0.0);
    let shapes = outlines(&[slab(5.0, 15.0, 0.0, 4_000.0, &ground)]);
    assert_eq!(shapes.len(), 1);
    assert_eq!(
        edge(&shapes[0].floor),
        [
            (5.0, 500.0),
            (9.0, 500.0),
            (10.0, 2_000.0),
            (11.0, 500.0),
            (15.0, 500.0)
        ]
    );
}

#[test]
fn a_layer_lower_than_a_hill_ends_at_its_slopes() {
    let terrain = hill();
    let ground = Ground::new(&terrain, 0.0);
    let shapes = outlines(&[slab(0.0, 20.0, 0.0, 1_250.0, &ground)]);
    assert_eq!(shapes.len(), 2);
    assert_eq!(edge(&shapes[0].ceiling), [(0.0, 1_250.0), (9.5, 1_250.0)]);
    assert_eq!(
        edge(&shapes[0].floor),
        [(0.0, 500.0), (9.0, 500.0), (9.5, 1_250.0)]
    );
    assert_eq!(edge(&shapes[1].ceiling)[0], (10.5, 1_250.0));
}

#[test]
fn unknown_ground_is_not_sea_level() {
    let ground = Ground::new(&[], 800.0);
    assert_eq!(ground.elevation_ft(3.0, GroundUnder::Path), 800.0);
    let terrain = hill();
    let known = Ground::new(&terrain, 800.0);
    assert_eq!(known.elevation_ft(9.5, GroundUnder::Path), 1_250.0);
    assert_eq!(known.elevation_ft(9.5, GroundUnder::Corridor), 2_500.0);
    assert_eq!(known.elevation_ft(50.0, GroundUnder::Path), 500.0);
}
