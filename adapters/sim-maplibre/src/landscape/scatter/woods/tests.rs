use super::*;
use crate::landcover::CoverArea;

fn forest(from: f64, to: f64) -> Result<LandCover, &'static str> {
    let area = CoverArea {
        extent: COVER_SIDE as f64,
        rings: vec![vec![[from, 0.0], [to, 0.0], [to, 512.0], [from, 512.0]]],
    };
    LandCover::from_areas(&[area], [&[], &[], &[], &[]], |_, _| {}).ok_or("no forest")
}

#[test]
fn a_crown_needs_two_wooded_cells_and_stands_on_one_of_them() -> Result<(), &'static str> {
    let cover = forest(0.0, 101.0)?;
    // The last wooded column still fills two of the four cells.
    for (x, wooded) in [(0, true), (98, true), (100, true), (102, false)] {
        for y in (0..64).step_by(2) {
            let tree = tree_of_four([x, y], &cover);
            assert_eq!(tree.is_some(), wooded, "{x} {y}");
            if let Some(([cx, cy], seed)) = tree {
                assert!(cover.contains(cx, cy));
                assert!(cx - x < 2 && cy - y < 2);
                assert_eq!(seed, hash(cx as u32, cy as u32));
            }
        }
    }
    Ok(())
}

#[test]
fn one_crown_in_four_lasts() {
    let side = BLOCK_CELLS as usize;
    let all = (0..side)
        .step_by(2)
        .flat_map(|y| (0..side).step_by(2).map(move |x| (x, y)));
    let (lasting, others): (Vec<_>, Vec<_>) = all.partition(|&(x, y)| is_coarse(x, y));
    assert_eq!(lasting.len() * 3, others.len());
    // None of the four places is preferred, so the crowns do not stand in rows.
    for place in [(0, 0), (2, 0), (0, 2), (2, 2)] {
        let here = lasting.iter().filter(|&&(x, y)| (x % 4, y % 4) == place);
        assert!((200..=312).contains(&here.count()), "{place:?}");
    }
}

#[test]
fn blocks_tile_the_ring_without_overlap_and_across_the_date_line() {
    let cell_m = 6.5;
    let size = 1024;
    let eye = [100.0, 40_000.0];
    let mut seen = std::collections::BTreeSet::new();
    let (mut near, mut far) = (f64::INFINITY, 0.0_f64);
    for west in [0, WORLD_CELLS - size] {
        for north in [39 * size - size, 39 * size, 40 * size - size * 2] {
            for (block, distance) in blocks([west, north], size, eye, cell_m) {
                assert_eq!(block.size, BLOCK_CELLS as usize);
                assert!(block.x.is_multiple_of(block.size));
                seen.insert((block.x, block.y));
                near = near.min(distance);
                far = far.max(distance);
            }
        }
    }
    assert!(seen.iter().any(|&(x, _)| x as i64 > WORLD_CELLS / 2));
    assert!(seen.iter().any(|&(x, _)| (x as i64) < WORLD_CELLS / 2));
    let margin = 64.0 * std::f64::consts::SQRT_2 * cell_m;
    assert!(near > 0.6 * START_M - margin && far < RANGE_M + margin);
}

#[test]
fn small_tiles_keep_their_own_size() {
    let count = blocks([1000 * 64, 0], 64, [1000.0 * 64.0 - 300.0, 0.0], 6.5)
        .filter(|(block, _)| block.size == 64)
        .count();
    assert_eq!(count, 1);
}
