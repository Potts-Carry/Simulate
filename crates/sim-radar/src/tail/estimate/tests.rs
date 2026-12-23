use core::f64::consts::TAU;

use super::*;

const SET: Bursts = Bursts {
    pulses: 26.0,
    cells: 1.0,
    nyquist_m_s: 12.88,
};

#[test]
fn speeds_wrap_into_the_span_the_set_can_tell_apart() {
    for (speed, want) in [
        (0.0, 0.0),
        (12.0, 12.0),
        (14.0, 14.0 - 25.76),
        (-14.0, 25.76 - 14.0),
        (60.0, 60.0 - 51.52),
        (-60.0, 51.52 - 60.0),
    ] {
        let got = folded(speed, 12.88);
        assert!((got - want).abs() < 1.0e-9, "{speed}: {got}");
    }
}

type Complex = [f64; 2];

/// One burst of echoes in noise, as the receiver would sample it. Echo at each
/// of many evenly spaced speeds has its own random strength and phase, and
/// carries its share of a Gaussian spectrum on average.
fn burst(at: GateNoise, noise_share: f64, spread_m_s: f64) -> Vec<Complex> {
    const LINES: u32 = 64;
    let off = |line: u32| 7.0 * ((f64::from(line) + 0.5) / f64::from(LINES) - 0.5);
    let share = |line: u32| (-0.5 * off(line).powi(2)).exp();
    let total: f64 = (0..LINES).map(share).sum();
    let lines: Vec<[f64; 3]> = (0..LINES)
        .map(|n| {
            let scale = (0.5 * share(n) / total).sqrt();
            let turn = TAU * off(n) * spread_m_s / (2.0 * SET.nyquist_m_s);
            [
                scale * at.gaussian(2 * n),
                scale * at.gaussian(2 * n + 1),
                turn,
            ]
        })
        .collect();
    let hiss = (0.5 * noise_share).sqrt();
    (0..SET.pulses as u32)
        .map(|pulse| {
            let k = 2 * (LINES + pulse);
            let mut sum = [hiss * at.gaussian(k), hiss * at.gaussian(k + 1)];
            for [re, im, turn] in &lines {
                let (sin, cos) = (turn * f64::from(pulse)).sin_cos();
                sum[0] += re * cos - im * sin;
                sum[1] += re * sin + im * cos;
            }
            sum
        })
        .collect()
}

/// Mean power, and the speed in the phase from each pulse to the next.
fn moments(burst: &[Complex]) -> (f64, f64) {
    let power = burst.iter().map(|z| z[0] * z[0] + z[1] * z[1]).sum::<f64>() / burst.len() as f64;
    let (re, im) = burst
        .iter()
        .zip(burst.iter().skip(1))
        .fold((0.0, 0.0), |(re, im), (a, b)| {
            (
                re + a[0] * b[0] + a[1] * b[1],
                im + a[0] * b[1] - a[1] * b[0],
            )
        });
    (power, im.atan2(re) / TAU * 2.0 * SET.nyquist_m_s)
}

/// Runs the pulses this module stands for and compares their scatter.
#[test]
fn the_statistics_match_bursts_of_simulated_pulses() {
    const BURSTS: u32 = 2_500;
    for (signal_to_noise, spread_m_s) in [(100.0, 1.5), (100.0, 4.0), (10.0, 2.5), (3.0, 1.5)] {
        let drawn: Vec<(f64, f64)> = (0..BURSTS)
            .map(|n| {
                let at = GateNoise::of_radial(9, u128::from(n));
                moments(&burst(at, 1.0 / signal_to_noise, spread_m_s))
            })
            .collect();
        let count = f64::from(BURSTS);
        let mean = drawn.iter().map(|d| d.0).sum::<f64>() / count;
        let variance = drawn.iter().map(|d| (d.0 - mean).powi(2)).sum::<f64>() / count;
        let looks = mean * mean / variance;
        let want = SET.looks(signal_to_noise, spread_m_s);
        assert!((looks / want - 1.0).abs() < 0.15, "looks {looks}, {want}");
        let error = (drawn.iter().map(|d| d.1 * d.1).sum::<f64>() / count).sqrt();
        let want = SET.speed_error_m_s(signal_to_noise, spread_m_s);
        assert!(
            (error / want - 1.0).abs() < 0.12,
            "S/N {signal_to_noise}, spread {spread_m_s}: {error} against {want}"
        );
    }
}

#[test]
fn noise_as_loud_as_the_echo_leaves_no_speed() {
    let noise = GateNoise::of_radial(1, 1);
    assert_eq!(SET.read_speed(5.0, 0.99, 2.0, noise, 0), None);
    assert_eq!(SET.read_speed(5.0, f64::NAN, 2.0, noise, 0), None);
    let strong = SET.read_speed(40.0, 1.0e6, 0.5, noise, 0).unwrap();
    assert!((strong - folded(40.0, 12.88)).abs() < 1.0, "{strong}");
    assert!((SET.looks(0.0, 3.0) - 26.0).abs() < 1.0e-9);
}
