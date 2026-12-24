use super::*;
use crate::to_db;

fn close(got: f64, want: f64, share: f64) {
    assert!((got / want - 1.0).abs() < share, "{got} is not {want}");
}

const SET: PulsedRadar = PulsedRadar {
    frequency_hz: 5.370e9,
    peak_power_w: 70.0e3,
    pulse_length_s: 6.0e-6,
    pulse_rate_hz: 200.0,
    horizontal_beamwidth_deg: 1.1,
    vertical_beamwidth_deg: 4.1,
    sidelobe_db: -25.0,
    noise_power_dbm: -109.0,
};

/// Worked out apart from this crate.
#[test]
fn the_figures_give_the_radar_equation_worked_out_by_hand() {
    SET.validate().unwrap();
    close(SET.wavelength_m(), 0.055_827, 1.0e-4);
    close(to_db(SET.peak_gain()), 39.070, 1.0e-4);
    close(SET.weather_constant_w_m2(), 1.469_41e-4, 1.0e-5);
    close(SET.target_constant_w_m2(), 7.164_56e6, 1.0e-5);
    close(SET.noise_power_w(), 1.258_93e-14, 1.0e-5);
}

/// Spoils one figure of a set.
type Spoil = fn(&mut PulsedRadar);

const SPOILS: [(&str, Spoil); 8] = [
    ("frequency_hz", |set| set.frequency_hz = 94.0e9),
    ("peak_power_w", |set| set.peak_power_w = 0.0),
    ("pulse_length_s", |set| set.pulse_length_s = f64::NAN),
    ("pulse_rate_hz", |set| set.pulse_rate_hz = -1.0),
    ("horizontal_beamwidth_deg", |set| {
        set.horizontal_beamwidth_deg = 0.0;
    }),
    ("vertical_beamwidth_deg", |set| {
        set.vertical_beamwidth_deg = 40.0;
    }),
    ("sidelobe_db", |set| set.sidelobe_db = 3.0),
    ("noise_power_dbm", |set| set.noise_power_dbm = f64::NAN),
];

#[test]
fn a_figure_the_model_cannot_use_is_refused_by_name() {
    for (name, spoil) in SPOILS {
        let mut set = SET;
        spoil(&mut set);
        let Err(RfError::InvalidFigure { field, .. }) = set.validate() else {
            panic!("a bad {name} passed");
        };
        assert_eq!(field, name);
    }
}

#[test]
fn half_a_beamwidth_off_axis_costs_three_decibels_each_way() {
    assert!((two_way_response(2.05, 4.1, 0.0) - 0.25).abs() < 1.0e-12);
    assert_eq!(two_way_response(0.0, 4.1, 0.01), 1.0);
    assert!((two_way_response(40.0, 4.1, 0.01) - 1.0e-4).abs() < 1.0e-15);
}
