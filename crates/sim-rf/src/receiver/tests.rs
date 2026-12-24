use super::*;

const LOOKS: f64 = 200.0 / 12.0;

/// Speckle over `radials` radials of 200 gates.
fn draws(seed: u64, radials: u128, looks: f64) -> Vec<f64> {
    (0..radials)
        .flat_map(|radial| {
            let noise = GateNoise::of_radial(seed, radial);
            (0..200).map(move |gate| noise.speckle(gate, looks))
        })
        .collect()
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

#[test]
fn speckle_is_fair_and_calms_with_the_number_of_looks() {
    for looks in [LOOKS, 4.0 * LOOKS] {
        let drawn = draws(3, 500, looks);
        let middle = mean(&drawn);
        let squares: Vec<f64> = drawn.iter().map(|d| (d - middle).powi(2)).collect();
        // Five standard errors of a mean over 100,000 draws.
        let error = 5.0 / (looks * drawn.len() as f64).sqrt();
        assert!((middle - 1.0).abs() < error, "{middle}");
        let variance = mean(&squares) * looks;
        assert!((variance - 1.0).abs() < 0.05, "{variance}");
        assert!(drawn.iter().all(|d| *d >= 0.0));
    }
}

#[test]
fn noise_hangs_on_the_seed_the_radial_and_the_gate_alone() {
    assert_eq!(draws(3, 5, LOOKS), draws(3, 5, LOOKS));
    let base = GateNoise::of_radial(3, 10);
    assert_ne!(base, GateNoise::of_radial(4, 10));
    assert_ne!(base, GateNoise::of_radial(3, 11));
    assert_ne!(base, GateNoise::of_radial(3, 10 + (1 << 64)));
    assert_ne!(base.speckle(0, LOOKS), base.speckle(1, LOOKS));
}

/// A gamma law of this shape passes the bar once in 190 draws.
#[test]
fn noise_alone_rarely_passes_for_an_echo() {
    let drawn = draws(5, 500, LOOKS);
    let bar = detection_ratio(LOOKS);
    let passed = drawn.iter().filter(|d| **d >= bar).count() as f64 / drawn.len() as f64;
    assert!((0.003..0.008).contains(&passed), "{passed}");
}
