use super::{EngineGauges, EngineReadout, InstrumentNeedles, NEEDLE_HANDS_PER_SLOT, NEEDLE_SLOTS};

#[test]
fn every_channel_holds_its_angle_and_visibility() {
    assert_eq!(NEEDLE_SLOTS, 32);
    let mut needles = InstrumentNeedles::default();
    let last = InstrumentNeedles::channel(NEEDLE_SLOTS - 1, NEEDLE_HANDS_PER_SLOT - 1).unwrap();
    needles.set(NEEDLE_SLOTS - 1, NEEDLE_HANDS_PER_SLOT - 1, 1.25);
    needles.set_visible(NEEDLE_SLOTS - 1, NEEDLE_HANDS_PER_SLOT - 1, false);
    assert!((needles.angle_rad(last) - 1.25).abs() < 1e-6);
    assert!(!needles.visible(last));
    assert!(needles.visible(0));
    needles.set_visible(NEEDLE_SLOTS - 1, NEEDLE_HANDS_PER_SLOT - 1, true);
    assert!(needles.visible(last));
    assert_eq!(InstrumentNeedles::channel(NEEDLE_SLOTS, 0), None);
    needles.set(0, 0, f64::NAN);
    assert_eq!(needles.angle_rad(0), 0.0);
}

#[test]
fn engine_gauges_hold_four_engines_and_turboprop_defaults() {
    let default_readout = EngineReadout::default();
    assert_eq!(default_readout.power_hp, 0.0);
    assert_eq!(default_readout.itt_deg_c, 0.0);
    assert_eq!(default_readout.n1_pct, 0.0);
    assert_eq!(default_readout.torque_ft_lb, 0.0);

    let gauges = EngineGauges {
        engines: [
            EngineReadout {
                fuel_flow_gph: 220.0,
                power_hp: 3_100.0,
                itt_deg_c: 890.0,
                n1_pct: 100.0,
                torque_ft_lb: 15_900.0,
                ..EngineReadout::default()
            },
            EngineReadout {
                fuel_flow_gph: 215.0,
                ..EngineReadout::default()
            },
            EngineReadout {
                fuel_flow_gph: 218.0,
                ..EngineReadout::default()
            },
            EngineReadout {
                fuel_flow_gph: 222.0,
                ..EngineReadout::default()
            },
        ],
        ..EngineGauges::default()
    };
    assert!((gauges.total_fuel_flow_gph() - 875.0).abs() < 1e-9);
    assert_eq!(gauges.engine(0).map(|e| e.power_hp), Some(3_100.0));
    assert_eq!(gauges.engine(3).map(|e| e.fuel_flow_gph), Some(222.0));
    assert!(gauges.engine(4).is_none());
}

#[test]
fn drum_wheels_and_flags_are_kept_per_slot() {
    use super::DRUM_WHEELS_PER_SLOT;
    let mut needles = InstrumentNeedles::default();
    let last = NEEDLE_SLOTS - 1;
    needles.set_wheel(last, DRUM_WHEELS_PER_SLOT - 1, 2.5);
    let channel = InstrumentNeedles::wheel_channel(last, DRUM_WHEELS_PER_SLOT - 1).unwrap();
    assert!((needles.wheel(channel) - 2.5).abs() < 1e-6);
    assert!(needles.drum_live(last) && !needles.flagged(last));
    needles.set_slot_state(last, false, true);
    assert!(!needles.drum_live(last) && needles.flagged(last));
    assert!(needles.drum_live(0) && !needles.flagged(0));
    assert_eq!(InstrumentNeedles::wheel_channel(NEEDLE_SLOTS, 0), None);
}

#[test]
fn engine_readout_carries_second_spool_and_running_state() {
    let default_readout = EngineReadout::default();
    assert!(!default_readout.running);
    assert_eq!(default_readout.n2_pct, 0.0);

    let fan = EngineReadout {
        running: true,
        n1_pct: 62.5,
        n2_pct: 84.0,
        fuel_flow_gph: 140.0,
        ..EngineReadout::default()
    };
    assert!(fan.running);
    assert_eq!(fan.n1_pct, 62.5);
    assert_eq!(fan.n2_pct, 84.0);
    assert_eq!(fan.fuel_flow_gph, 140.0);
}
