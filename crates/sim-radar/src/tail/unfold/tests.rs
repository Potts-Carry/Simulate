use super::*;

const SET: Unwrapping = Unwrapping {
    nyquist_m_s: 12.88,
    gate_m: 150.0,
    at_antenna_m_s: 5.0,
};
const NOBODY: [Option<f64>; 2] = [None, None];

/// Wraps `speed` at each of 300 gates, `None` where there is no echo.
fn wrapped(speed: impl Fn(usize) -> Option<f64>) -> Vec<Option<f64>> {
    (0..300)
        .map(|gate| speed(gate).map(|speed| folded(speed, SET.nyquist_m_s)))
        .collect()
}

fn same(got: Option<f64>, want: Option<f64>) -> bool {
    match (got, want) {
        (Some(got), Some(want)) => (got - want).abs() < 1.0e-9,
        (got, want) => got == want,
    }
}

/// Wind 5 m/s at the antenna, 65 m/s from 20 km on.
fn rising(gate: usize) -> f64 {
    5.0 + 60.0 * (gate as f64 * 150.0 / 20.0e3).min(1.0)
}

/// Opposite winds either side of a silent eye from gate 60 to gate 160.
fn eye(gate: usize) -> Option<f64> {
    match gate {
        0..60 => Some(5.0),
        60..160 => None,
        _ => Some(-50.0),
    }
}

#[test]
fn a_wind_that_grows_far_past_the_wrap_is_followed_all_the_way() {
    let speeds = SET.unwrap(&wrapped(|gate| Some(rising(gate))), |_| NOBODY);
    for (gate, got) in speeds.iter().enumerate() {
        assert!(same(*got, Some(rising(gate))), "gate {gate}: {got:?}");
    }
}

#[test]
fn rain_beyond_a_silent_eye_waits_for_another_ray_to_place_it() {
    let raw = wrapped(eye);
    let alone = SET.unwrap(&raw, |_| NOBODY);
    assert!(alone[..60].iter().all(|speed| same(*speed, Some(5.0))));
    assert!(alone[60..].iter().all(Option::is_none));
    let placed = SET.unwrap(&raw, |_| [None, Some(-46.0)]);
    assert!((0..300).all(|gate| same(placed[gate], eye(gate))));
}

#[test]
fn one_noisy_gate_of_another_ray_does_not_carry_a_rain_band_away() {
    let other = |gate: usize| [Some(if gate == 160 { 3.0 } else { -48.0 }), None];
    let placed = SET.unwrap(&wrapped(eye), other);
    assert!((0..300).all(|gate| same(placed[gate], eye(gate))));
}

#[test]
fn rays_that_differ_by_a_wrap_place_nothing() {
    let split = |_| [Some(-50.0), Some(-50.0 + 2.0 * 12.88)];
    let placed = SET.unwrap(&wrapped(eye), split);
    assert!(placed[60..].iter().all(Option::is_none));
}

#[test]
fn an_unknown_wind_at_the_antenna_leaves_the_whole_ray_to_the_others() {
    let lost = Unwrapping {
        at_antenna_m_s: f64::NAN,
        ..SET
    };
    let raw = wrapped(|gate| Some(rising(gate)));
    assert!(lost.unwrap(&raw, |_| NOBODY).iter().all(Option::is_none));
    let placed = lost.unwrap(&raw, |gate| [Some(rising(gate) + 2.0), None]);
    assert!((0..300).all(|gate| same(placed[gate], Some(rising(gate)))));
}
