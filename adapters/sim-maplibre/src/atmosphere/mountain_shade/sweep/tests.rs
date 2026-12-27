use super::*;

const SIDE: usize = 128;
const CELL_M: f64 = 100.0;
/// So large that the earth is flat.
const FLAT: f64 = 1e15;

fn sun(azimuth_deg: f64, elevation_deg: f64) -> [f64; 3] {
    let (azimuth, elevation) = (azimuth_deg.to_radians(), elevation_deg.to_radians());
    [
        azimuth.sin() * elevation.cos(),
        azimuth.cos() * elevation.cos(),
        elevation.sin(),
    ]
}

fn table(cells: &[f32], radius_m: f64) -> Heights<'_> {
    Heights {
        cells,
        side: SIDE,
        cell_m: CELL_M,
        radius_m,
    }
}

fn shade(cells: &[f32], radius_m: f64, azimuth: f64, elevation: f64) -> Vec<[f32; 2]> {
    let light = Light::new(sun(azimuth, elevation)).unwrap();
    ceilings(&table(cells, radius_m), light, |_| [NOTHING_M; 2])
}

fn peak(col: usize, row: usize, height: f32) -> Vec<f32> {
    let mut cells = vec![0.0; SIDE * SIDE];
    // Three cells wide, so that it stays whole on the lines of the light.
    for dy in 0..3 {
        for dx in 0..3 {
            cells[(row + dy - 1) * SIDE + col + dx - 1] = height;
        }
    }
    cells
}

/// A peak's shadow lies opposite the sun and is as long as the sun's height says, whatever
/// way the light comes from.
#[test]
fn a_peak_casts_its_shadow_away_from_the_sun() {
    for azimuth in (0..360).step_by(15).map(f64::from) {
        let cells = peak(64, 64, 1_000.0);
        let tops = shade(&cells, FLAT, azimuth, 20.0);
        for distance in [10.0, 20.0] {
            let away = (azimuth + 180.0).to_radians();
            let col = 64.0 + away.sin() * distance;
            let row = 64.0 - away.cos() * distance;
            // The end of the ray lies between cells. The corner of the peak and the cells
            // looked at are each up to 1.4 cells closer, and rounding adds a half: 121 m of
            // height at this sun, and 10 m for the width of the sun's disc.
            let found = (-1..=1)
                .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
                .map(|(dx, dy)| {
                    let at = (row.round() as i64 + dy) * SIDE as i64 + col.round() as i64 + dx;
                    tops[at as usize][1]
                })
                .fold(f32::MIN, f32::max);
            let expected = 1_000.0 - distance * CELL_M * 20.0_f64.to_radians().tan();
            assert!(
                (-110.0..135.0).contains(&(f64::from(found) - expected)),
                "azimuth {azimuth}, {distance} cells: {found} for {expected}"
            );
        }
        let toward = azimuth.to_radians();
        let col = (64.0 + toward.sin() * 15.0).round() as usize;
        let row = (64.0 - toward.cos() * 15.0).round() as usize;
        assert!(tops[row * SIDE + col][1] < 0.0, "shade towards the sun");
    }
}

/// A ridge keeps its full height in the shade far behind it. Repeated blending would lower it.
#[test]
fn a_long_ridge_keeps_its_height_at_a_slanted_sun() {
    let mut cells = vec![0.0; SIDE * SIDE];
    for row in 0..SIDE {
        cells[row * SIDE + 100] = 2_000.0;
    }
    let tops = shade(&cells, FLAT, 70.0, 10.0);
    let across_m = 60.0 * CELL_M / 70.0_f64.to_radians().sin();
    let expected = 2_000.0 - across_m * 10.0_f64.to_radians().tan();
    let [full, first] = tops[80 * SIDE + 40];
    assert!(full < first);
    let middle = f64::from(full + first) * 0.5;
    assert!((middle - expected).abs() < 15.0, "{middle} for {expected}");
    // The sun's disc is half a degree wide.
    let blur = f64::from(first - full);
    let half_degree = across_m * 0.0093 / 10.0_f64.to_radians().cos().powi(2);
    assert!((blur - half_degree).abs() < 4.0, "{blur} for {half_degree}");
}

#[test]
fn level_ground_is_never_in_its_own_shade() {
    let cells = vec![500.0; SIDE * SIDE];
    for azimuth in [0.0, 33.0, 135.0, 250.0] {
        for radius in [FLAT, 6_371_000.0] {
            let tops = shade(&cells, radius, azimuth, 1.0);
            assert!(tops.iter().all(|[_, first]| *first < 500.0));
        }
    }
}

/// The near table must know the mountains outside of it.
#[test]
fn shade_comes_in_over_the_edge() {
    let cells = vec![0.0; SIDE * SIDE];
    let light = Light::new(sun(90.0, 5.0)).unwrap();
    let tops = ceilings(&table(&cells, FLAT), light, |[col, row]| {
        assert!(col >= 127.0 || !(0.0..=127.0).contains(&row));
        [900.0, 1_000.0]
    });
    let [full, first] = tops[64 * SIDE + 100];
    let sunk = 27.0 * CELL_M * 5.0_f64.to_radians().tan();
    assert!((f64::from(first) - (1_000.0 - sunk)).abs() < 15.0);
    assert!((f64::from(full) - (900.0 - sunk)).abs() < 15.0);
}

/// Over 6 km the ground falls 2.8 m below a level line, so the shade reaches higher above it.
#[test]
fn the_round_earth_sinks_below_the_light() {
    let mut cells = vec![0.0; SIDE * SIDE];
    for row in 0..SIDE {
        cells[row * SIDE + 63] = 1_000.0;
    }
    let far = |radius| shade(&cells, radius, 90.0, 5.0)[63 * SIDE + 3][1];
    let gain = far(6_371_000.0) - far(FLAT);
    assert!((gain - 2.8).abs() < 0.2, "{gain}");
}

#[test]
fn no_light_from_a_sun_that_is_set_or_overhead() {
    assert!(Light::new(sun(90.0, -1.0)).is_none());
    assert!(Light::new([0.0, 0.0, 1.0]).is_none());
    assert!(Light::new([f64::NAN; 3]).is_none());
}
