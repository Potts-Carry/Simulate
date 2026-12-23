use super::*;

const BAND_BYTES: usize = ROW_BYTES * LIVE_FACE_BAND_PX as usize;

fn plain(bands: usize, texel: [u8; 4]) -> Vec<u8> {
    texel.repeat(bands * BAND_BYTES / 4)
}

#[test]
fn a_band_reaches_every_level_and_leaves_its_neighbours_alone() {
    let mut face = LiveFace::dark();
    let red = [200, 20, 10, 255];
    face.redraw(2 * LIVE_FACE_BAND_PX, &plain(1, red))
        .expect("one band");
    let sides: Vec<_> = face.band(2).map(|rows| rows.side).collect();
    assert_eq!(sides, [768, 384, 192, 96, 48, 24, 12, 6, 3]);
    for rows in face.band(2) {
        let whole = rows.side * LIVE_FACE_BAND_PX / LIVE_FACE_PX;
        assert_eq!(rows.first_row, rows.side * 2 / 12);
        assert_eq!(rows.rows, whole.max(1));
        let bytes = (rows.side * rows.rows * 4) as usize;
        assert_eq!(rows.rgba.len(), bytes);
        if whole > 0 {
            assert!(rows.rgba.as_chunks::<4>().0.iter().all(|px| *px == red));
        }
    }
    for untouched in [1, 3] {
        let finest = face.band(untouched).next().expect("finest level");
        assert!(finest.rgba.iter().all(|byte| *byte == 0));
    }
}

#[test]
fn coarser_levels_average_light_not_bytes() {
    let mut face = LiveFace::dark();
    // Alternate rows of white and black: half the light, which is 188 in sRGB.
    let rows: Vec<u8> = (0..LIVE_FACE_BAND_PX)
        .flat_map(|row| [if row % 2 == 0 { 255 } else { 0 }; ROW_BYTES])
        .collect();
    face.redraw(0, &rows).expect("one band");
    let half = face.band(0).nth(1).expect("second level");
    assert!(
        half.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| *px == [188, 188, 188, 128])
    );
}

#[test]
fn only_changed_bands_are_marked() {
    let mut face = LiveFace::dark();
    let mut picture = plain(BANDS, [9, 9, 9, 0]);
    face.redraw(0, &picture).expect("whole face");
    assert_eq!(face.revisions(), [1; BANDS]);
    picture[5 * BAND_BYTES + 17] = 200;
    face.redraw(0, &picture).expect("whole face");
    let mut expected = [1; BANDS];
    expected[5] = 2;
    assert_eq!(face.revisions(), expected);
}

#[test]
fn partial_bands_and_rows_off_the_face_are_refused() {
    let mut face = LiveFace::dark();
    let band = plain(1, [1; 4]);
    for (first_row, rgba) in [
        (1, &band[..]),
        (0, &band[4..]),
        (0, &[]),
        (LIVE_FACE_PX, &band[..]),
        (LIVE_FACE_PX - LIVE_FACE_BAND_PX, &plain(2, [1; 4])[..]),
    ] {
        assert!(matches!(
            face.redraw(first_row, rgba),
            Err(MapAdapterError::LiveFaceRows { .. })
        ));
    }
    assert_eq!(face.revisions(), [0; BANDS]);
}
