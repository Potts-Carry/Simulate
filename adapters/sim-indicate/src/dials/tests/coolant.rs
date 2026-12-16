use super::{EngineGauges, FIGHTER, GaugeIndications, dials, slot, values};

#[test]
fn both_coolant_hands_read_their_own_nonuniform_fan() {
    let panel = dials(FIGHTER);
    let gauge = |degrees| EngineGauges {
        coolant_temperature_k: Some(degrees + 273.15),
        ..EngineGauges::default()
    };
    for (temperature, angle) in [
        (50., 60.),
        (55., 57.),
        (60., 52.6),
        (70., 41.1),
        (80., 26.8),
        (100., 0.),
    ] {
        for sign in [-1., 1.] {
            let delta = sign * (100. - temperature);
            let data = GaugeIndications {
                engines: vec![gauge(100. + delta), gauge(100. - delta)],
                ..GaugeIndications::default()
            };
            for (name, wanted) in [
                ("engine_coolant_left", sign * angle),
                ("engine_coolant_right", -sign * angle),
            ] {
                let dial = &slot(&panel, name).dial;
                let pose = dial.pose(&values(dial, &data));
                assert!(!pose.flag);
                let theta = f64::from(pose.pointers[0].angle_rad).to_degrees();
                assert!(
                    (theta - wanted).abs() < 0.02,
                    "{name} at {wanted} read {theta}"
                );
            }
        }
    }
}
