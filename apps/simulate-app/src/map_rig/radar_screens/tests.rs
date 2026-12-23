use sim_core::TICKS_PER_SECOND;

use super::*;

fn at(seconds: f64) -> SimInstant {
    SimInstant::from_ticks_u128((seconds * TICKS_PER_SECOND as f64) as u128)
}

/// Rows of band `number` of a picture that is redrawn over and over.
fn band(number: u32) -> Range<u32> {
    let first = number * LIVE_FACE_BAND_PX % LIVE_FACE_PX;
    first..first + LIVE_FACE_BAND_PX
}

#[test]
fn flowing_pictures_are_redrawn_in_bands_and_cut_ones_whole() {
    let mut screens = RadarScreens::new().expect("screens");
    let whole = 0..LIVE_FACE_PX;
    let cut = (whole.clone(), Some(whole));
    assert_eq!(screens.rows(at(1.0)), cut);
    for frame in 0..60 {
        let console = (frame % 2 == 1).then(|| band(frame / 2));
        let shown = screens.rows(at(1.0 + f64::from(frame) / 60.0));
        assert_eq!(shown, (band(frame), console), "frame {frame}");
    }
    assert_eq!(screens.rows(at(9.0)), cut);
    assert_eq!(screens.rows(at(8.9)), cut);
}
