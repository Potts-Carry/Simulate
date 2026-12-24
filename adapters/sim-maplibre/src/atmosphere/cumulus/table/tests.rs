use super::*;

const PLANET_M: f64 = 6_371_000.0;
const SKY: Sky = Sky {
    cover: 0.45,
    depth_m: 2_900.0,
};

fn table(centre: DVec3, sky: Sky) -> Table {
    let stages = super::super::tests::stages().unwrap_or_default();
    Table::new(centre.normalize(), PLANET_M, sky, stages)
}

#[test]
fn squares_near_the_viewer_list_clouds_and_say_where_the_list_ends() {
    let table = table(DVec3::new(0.3, -0.8, 0.6), SKY);
    let cells = (SIDE * SIDE) as usize;
    let layers: Vec<_> = table.texels.chunks(cells).collect();
    assert_eq!(layers.len(), LAYERS as usize);
    let used: Vec<_> = layers
        .iter()
        .map(|layer| layer.iter().filter(|[_, word]| *word != 0).count())
        .collect();
    tracing::debug!(?used, cells, "squares with at least so many clouds");
    assert!(used.is_sorted_by(|a, b| a >= b), "{used:?}");
    assert!(used.first().is_some_and(|&n| n > cells / 2), "{used:?}");
    // Dropping the smallest clouds of a crowded square must stay rare.
    assert!(used.last().is_some_and(|&n| n < cells / 20), "{used:?}");
}

#[test]
fn a_point_keeps_its_place_in_the_table_while_the_viewer_moves() {
    let home = DVec3::new(0.3, -0.8, 0.6).normalize();
    let table = table(home, SKY);
    let spot = (home + DVec3::new(0.004, 0.002, 0.003)).normalize() * (PLANET_M + 1_500.0);
    let seen = |viewer: DVec3| {
        let basis = axes(viewer.normalize());
        let local = basis.map(|axis| (spot - viewer).dot(axis) as f32);
        table.rows(basis, viewer).map(|[a, b, c, d]| {
            let [x, y, z] = local;
            a * x + b * y + c * z + d
        })
    };
    let first = seen(home * (PLANET_M + 1_000.0));
    let moved = (home + DVec3::new(-0.0005, 0.0006, 0.0)).normalize();
    assert!(table.serves(moved, PLANET_M, SKY));
    let second = seen(moved * (PLANET_M + 3_000.0));
    for (a, b) in first.iter().zip(second) {
        assert!((a - b).abs() < 0.1, "{a} against {b}");
    }
}

#[test]
fn a_new_table_is_made_for_new_weather_or_a_distant_viewer() {
    let home = DVec3::Y;
    let table = table(home, SKY);
    assert!(table.serves(home, PLANET_M, SKY));
    let far = (home + DVec3::X * 0.002).normalize();
    assert!(!table.serves(far, PLANET_M, SKY));
    assert!(!table.serves(home, PLANET_M, Sky { cover: 0.5, ..SKY }));
}
