use super::*;

fn value(bits: u16) -> f32 {
    let size = f32::from_bits(u32::from(bits & 0x7fff) << 13) * 112.0_f32.exp2();
    if bits & 0x8000 == 0 { size } else { -size }
}

#[test]
fn heights_survive_as_half_floats() {
    assert_eq!(half(0.0), 0);
    assert_eq!(half(1.0), 0x3c00);
    assert_eq!(half(-2.0), 0xc000);
    for height in [0.3_f32, 12.7, 255.4, 1_023.0, 2_047.3, -1_999.6, 4_000.0] {
        let error = (value(half(height)) - height).abs();
        assert!(error <= height.abs() / 2_048.0, "{height}: {error}");
    }
}

#[test]
fn the_middle_ignores_places_without_elevation() {
    assert_eq!(middle(&[NOTHING_M, 100.0, 300.0]), 200.0);
    assert_eq!(middle(&[NOTHING_M]), 0.0);
}

#[test]
fn the_wide_shade_is_blended_and_ends_at_its_edge() {
    let mut tops = vec![[0.0, 10.0]; SIDE * SIDE];
    tops[SIDE + 1] = [100.0, 110.0];
    let place = |cell: f64| (cell + 0.5) / SIDE as f64;
    assert_eq!(sample(&tops, [place(1.0), place(1.0)]), [100.0, 110.0]);
    assert_eq!(sample(&tops, [place(1.5), place(1.0)]), [50.0, 60.0]);
    assert_eq!(sample(&tops, [-0.1, 0.5]), [NOTHING_M; 2]);
}
