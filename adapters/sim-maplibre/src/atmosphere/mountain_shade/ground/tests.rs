use super::*;
use maplibre::terrain::LoadedDem;

#[test]
fn a_region_keeps_the_eye_in_its_middle_and_stays_on_the_grid() {
    let eye = [0.5231, 0.3517];
    let region = Region::around(eye, 14);
    assert!(region.serves(eye));
    let [u, v] = region.locate(eye);
    assert!((u - 0.5).abs() <= 0.5 / 16.0 + 1e-9 && (v - 0.5).abs() <= 0.5 / 16.0 + 1e-9);
    let near = [eye[0] + 0.5 / 16_384.0, eye[1]];
    assert!(region.serves(near));
    assert!(!region.serves([eye[0] + 3.0 / 16_384.0, eye[1]]));
    let cell = region.position([10.0, 20.0]);
    let [u, v] = region.locate(cell);
    assert!((u * SIDE as f64 - 10.5).abs() < 1e-6 && (v * SIDE as f64 - 20.5).abs() < 1e-6);
}

#[test]
fn a_region_reaches_over_the_date_line() {
    let region = Region::around([0.99999, 0.4], 12);
    let [east, _] = region.locate([0.00001, 0.4]);
    let [west, _] = region.locate([0.99999, 0.4]);
    assert!(east > west && (east - west) < 0.01, "{west} {east}");
}

/// A slope of one metre per sample, read through a tile two zooms above the table's own.
#[test]
fn heights_come_from_the_right_part_of_a_coarser_tile() {
    let dim = 256_u32;
    let stride = dim + 4;
    let pixels = (0..stride * stride)
        .flat_map(|i| [(i % stride) as u8, 0, 0, 255])
        .collect::<Vec<_>>();
    let dem = DemTile::from_raw_parts(dim, stride, pixels, [1.0, 0.0, 0.0, 0.0], 0.0, 255.0);
    let dem = LoadedDem::new(dem.unwrap());
    let coords = |x, y, z| WorldTileCoords {
        x,
        y,
        z: ZoomLevel::new(z),
    };
    let region = Region::around([0.5, 0.5], 14);
    let piece = |tile, at| Piece {
        dem: Arc::clone(dem.as_ref()),
        dem_at: coords(2_048, 2_048, 12),
        tile,
        at,
        cells: BLOCK_CELLS,
    };
    let mut survey = Survey::new(Sources {
        region,
        version: 0,
        exaggeration: 2.0,
        pieces: vec![
            piece(coords(8_192, 8_192, 14), [0, 0]),
            piece(coords(8_194, 8_192, 14), [32, 0]),
        ],
    });
    assert!(survey.step() && survey.step() && !survey.step());
    let cells = survey.finish().cells;
    let at = |col: usize| cells[5 * SIDE + col];
    // 256 samples over four table tiles of 32 cells: two samples in a cell.
    assert!((at(11) - at(10) - 4.0).abs() < 1e-3);
    assert!((at(32) - at(0) - 2.0 * 128.0).abs() < 1e-3);
    assert_eq!(at(64), NOTHING_M);
}
