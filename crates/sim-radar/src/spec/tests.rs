use super::*;

#[test]
fn the_wp3d_set_paints_whole_radials_from_many_pulses() {
    let spec = RadarSpec::wp3d_lower_fuselage();
    spec.validate().unwrap();
    assert!((spec.looks_per_radial() - 200.0 / 12.0).abs() < 1.0e-9);
    assert_eq!(
        spec.radial_period().ticks_u128() * 360,
        spec.turn_period.ticks_u128()
    );
}

/// Spoils one figure of a specification.
type Spoil = fn(&mut RadarSpec);

const SPOILS: [(&str, Spoil); 7] = [
    ("peak_power_w", |spec| spec.set.peak_power_w = 0.0),
    ("gate_m", |spec| spec.gate_m = f64::INFINITY),
    ("tilt_limit_deg", |spec| spec.tilt_limit_deg = -1.0),
    ("stabilization_limit_deg", |spec| {
        spec.stabilization_limit_deg = f64::NAN;
    }),
    ("radials_per_turn", |spec| spec.radials_per_turn = 0),
    ("radials_per_turn", |spec| spec.radials_per_turn = 1_001),
    ("radials_per_turn", |spec| spec.turn_period = TickSpan::ZERO),
];

#[test]
fn a_figure_the_model_cannot_use_is_refused_by_name() {
    for (name, spoil) in SPOILS {
        let mut spec = RadarSpec::wp3d_lower_fuselage();
        spoil(&mut spec);
        let Err(RadarError::Rf(RfError::InvalidFigure { field, .. })) = spec.validate() else {
            panic!("a bad {name} passed");
        };
        assert_eq!(field, name);
    }
}
