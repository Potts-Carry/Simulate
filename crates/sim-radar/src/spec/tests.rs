use super::*;

fn close(got: f64, want: f64, share: f64) {
    assert!((got / want - 1.0).abs() < share, "{got} is not {want}");
}

/// Worked out apart from this crate, from the published figures.
#[test]
fn the_wp3d_figures_give_the_radar_equation_worked_out_by_hand() {
    let spec = RadarSpec::wp3d_lower_fuselage();
    spec.validate().unwrap();
    close(spec.wavelength_m(), 0.055_827, 1.0e-4);
    close(precipitation::to_db(spec.peak_gain()), 39.070, 1.0e-4);
    close(spec.weather_constant_w_m2(), 1.469_41e-4, 1.0e-5);
    close(spec.target_constant_w_m2(), 7.164_56e6, 1.0e-5);
    close(spec.noise_power_w(), 1.258_93e-14, 1.0e-5);
    close(spec.looks_per_radial(), 200.0 / 12.0, 1.0e-12);
    assert_eq!(
        spec.radial_period().ticks_u128() * 360,
        spec.turn_period.ticks_u128()
    );
}

/// Spoils one figure of a specification.
type Spoil = fn(&mut RadarSpec);

const SPOILS: [(&str, Spoil); 14] = [
    ("frequency_hz", |spec| spec.frequency_hz = 94.0e9),
    ("peak_power_w", |spec| spec.peak_power_w = 0.0),
    ("pulse_length_s", |spec| spec.pulse_length_s = f64::NAN),
    ("pulse_rate_hz", |spec| spec.pulse_rate_hz = -1.0),
    ("gate_m", |spec| spec.gate_m = f64::INFINITY),
    ("horizontal_beamwidth_deg", |spec| {
        spec.horizontal_beamwidth_deg = 0.0;
    }),
    ("vertical_beamwidth_deg", |spec| {
        spec.vertical_beamwidth_deg = 40.0;
    }),
    ("tilt_limit_deg", |spec| spec.tilt_limit_deg = -1.0),
    ("stabilization_limit_deg", |spec| {
        spec.stabilization_limit_deg = f64::NAN;
    }),
    ("sidelobe_db", |spec| spec.sidelobe_db = 3.0),
    ("noise_power_dbm", |spec| spec.noise_power_dbm = f64::NAN),
    ("radials_per_turn", |spec| spec.radials_per_turn = 0),
    ("radials_per_turn", |spec| spec.radials_per_turn = 1_001),
    ("radials_per_turn", |spec| spec.turn_period = TickSpan::ZERO),
];

#[test]
fn a_figure_the_model_cannot_use_is_refused_by_name() {
    for (name, spoil) in SPOILS {
        let mut spec = RadarSpec::wp3d_lower_fuselage();
        spoil(&mut spec);
        let Err(RadarError::InvalidSpec { field, .. }) = spec.validate() else {
            panic!("a bad {name} passed");
        };
        assert_eq!(field, name);
    }
}
