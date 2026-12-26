use super::*;

const BAND_BYTES: usize = ROW_BYTES * LIVE_FACE_BAND_PX as usize;

fn plain(bands: usize, texel: [u8; 4]) -> Vec<u8> {
    texel.repeat(bands * BAND_BYTES / 4)
}

#[test]
fn a_band_is_averaged_to_a_face_without_its_finest_levels() {
    let mut face = LiveFace::dark();
    let red = [200, 20, 10, 255];
    face.redraw(2 * LIVE_FACE_BAND_PX, &plain(1, red))
        .expect("one band");
    for (dropped, side) in (0..).zip([768, 384, 192, 96, 48, 24, 12]) {
        let rows = face.band(2, dropped).expect("a whole row at least");
        let height = side * LIVE_FACE_BAND_PX / LIVE_FACE_PX;
        assert_eq!(
            [rows.side, rows.first_row, rows.rows],
            [side, 2 * height, height]
        );
        assert_eq!(*rows.rgba, *red.repeat((side * height) as usize));
        for untouched in [1, 3] {
            let rows = face.band(untouched, dropped).expect("rows");
            assert!(rows.rgba.iter().all(|byte| *byte == 0));
        }
    }
    assert_eq!(face.band(2, 7), None, "half a row");
    assert_eq!(face.band(12, 0), None, "off the face");
}

#[test]
fn coarser_levels_average_light_not_bytes() {
    let mut face = LiveFace::dark();
    // Alternate rows of white and black: half the light, which is 188 in sRGB.
    let rows: Vec<u8> = (0..LIVE_FACE_BAND_PX)
        .flat_map(|row| [if row % 2 == 0 { 255 } else { 0 }; ROW_BYTES])
        .collect();
    face.redraw(0, &rows).expect("one band");
    let half = face.band(0, 1).expect("second level").rgba;
    assert_eq!(*half, *[188, 188, 188, 128].repeat(half.len() / 4));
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
