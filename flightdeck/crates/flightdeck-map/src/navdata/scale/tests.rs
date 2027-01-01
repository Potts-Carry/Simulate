use super::{DisplayMetrics, compute_map_symbology_scale};

#[test]
fn a_phone_that_unfolds_keeps_the_size_of_its_symbols() {
    let screen = |viewport_width_pt, viewport_height_pt| {
        compute_map_symbology_scale(DisplayMetrics {
            viewport_width_pt,
            viewport_height_pt,
            pixels_per_inch: 460.0,
            backing_scale: 3.0,
            viewing_distance_mm: 0.0,
            user_scale: 1.0,
        })
    };
    assert_eq!(screen(466.0, 678.0), screen(951.0, 669.0));
}
