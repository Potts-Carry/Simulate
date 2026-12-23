use super::*;

#[test]
fn the_wp3d_set_wraps_and_ends_where_noaa_says() {
    let spec = TailSpec::wp3d_tail();
    spec.validate().unwrap();
    // Published: 12.88 to 25.76 m/s for 1600 to 3200 pulses a second, and
    // 93.75 km.
    assert!((spec.set.nyquist_m_s() - 12.88).abs() < 0.02);
    let mut fast = spec.set;
    fast.pulse_rate_hz = 3_200.0;
    assert!((fast.nyquist_m_s() - 25.76).abs() < 0.04);
    assert!((spec.set.unambiguous_range_m() - 93.75e3).abs() < 100.0);
    assert!((spec.pulses_per_ray() - 26.667).abs() < 1.0e-3);
}

/// Spoils one figure of a specification.
type Spoil = fn(&mut TailSpec);

const SPOILS: [(&str, Spoil); 6] = [
    ("noise_power_dbm", |spec| {
        spec.set.noise_power_dbm = f64::NAN;
    }),
    ("gate_m", |spec| spec.gate_m = 0.0),
    ("gates", |spec| spec.gates = 0),
    ("gates", |spec| spec.gates = 700),
    ("tilt_deg", |spec| spec.tilt_deg = 0.0),
    ("rays_per_sweep", |spec| spec.rays_per_sweep = 1_001),
];

#[test]
fn a_figure_the_model_cannot_use_is_refused_by_name() {
    for (name, spoil) in SPOILS {
        let mut spec = TailSpec::wp3d_tail();
        spoil(&mut spec);
        let Err(RadarError::Rf(RfError::InvalidFigure { field, .. })) = spec.validate() else {
            panic!("a bad {name} passed");
        };
        assert_eq!(field, name);
    }
}
