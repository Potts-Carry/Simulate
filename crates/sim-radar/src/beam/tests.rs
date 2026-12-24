use super::*;

#[test]
fn slices_share_out_the_whole_beam_evenly_about_its_axis() {
    let cut = slices(3.0, 4.1);
    let total: f64 = cut.iter().map(|slice| slice.weight).sum();
    assert!((total - 1.0).abs() < 1.0e-12);
    let axis: f64 = cut.iter().map(|s| s.weight * s.elevation_rad).sum();
    assert!((axis.to_degrees() - 3.0).abs() < 1.0e-9);
    let step = cut[1].elevation_rad - cut[0].elevation_rad;
    assert!((step - slice_step_rad(4.1)).abs() < 1.0e-12);
}
