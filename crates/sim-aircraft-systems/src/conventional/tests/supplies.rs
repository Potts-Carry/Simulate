//! What installed avionics are told of their power.

use super::*;
use sim_avionics_bay::Signal;

/// The switches of the battery, the alternator and the avionics, with everything else off.
fn with_switches([battery, alternator, avionics]: [bool; 3]) -> SystemControls {
    let mut sys = SystemControls::cold_and_dark();
    sys.auxiliary.battery = battery;
    sys.auxiliary.alternator = alternator;
    sys.auxiliary.avionics = avionics;
    sys
}

#[test]
fn each_value_stands_where_its_name_does() {
    let quantity = Signal::quantity;
    assert_eq!(
        Supply::signals(),
        [
            quantity("elec.bus.main.voltage", "V"),
            quantity("elec.bus.avionics.voltage", "V"),
            quantity("elec.battery.current", "A"),
        ]
    );
    let supply = Supply {
        main_v: Some(28.),
        avionics_v: Some(0.),
        battery_a: None,
    };
    assert_eq!(supply.told(), [Some(28.), Some(0.), None]);
}

#[test]
fn a_bus_switched_off_has_no_volts_and_an_unknown_one_no_value() {
    let cruise = engines(2400., 65.);
    let told =
        |gauges: &EngineGauges, switches| Supply::of(gauges, &with_switches(switches)).told();
    assert_eq!(told(&cruise, [true; 3]), [Some(28.5), Some(28.5), Some(2.)]);
    let [main, avionics, _] = told(&cruise, [true, true, false]);
    assert_eq!((main, avionics), (Some(28.5), Some(0.)));
    assert_eq!(told(&cruise, [false, true, true]), [Some(0.); 3]);

    let silent = EngineGauges::default();
    assert_eq!(told(&silent, [true, true, true]), [None; 3]);
    assert_eq!(told(&silent, [true, true, false]), [None, Some(0.), None]);
    assert_eq!(told(&silent, [false; 3]), [Some(0.); 3]);
    // The battery alone feeds the buses, whatever the engine does.
    let [main, avionics, amps] = told(&silent, [true, false, true]);
    assert_eq!(main, avionics);
    assert!(main.is_some_and(|v| (23.5..24.).contains(&v)), "{main:?}");
    assert!(amps.is_some_and(|a| a < 0.), "{amps:?}");
}

#[test]
fn the_instruments_of_the_bank_and_avionics_go_by_the_same_buses() {
    for data in [
        engines(2400., 65.),
        engines(700., 65.),
        EngineGauges::default(),
    ] {
        for switches in 0..8_u8 {
            let sys = with_switches([1, 2, 4].map(|bit| switches & bit != 0));
            let bank = run(&mut Bank::default(), S, &data, &sys);
            let supply = Supply::of(&data, &sys);
            let live = |volts: Option<f64>| volts.filter(|v| *v > 0.);
            assert_eq!(bank.bus_v, live(supply.main_v), "{sys:?}");
            let avionics = live(supply.avionics_v).is_some();
            assert_eq!(bank.windows.avionics_powered, avionics, "{sys:?}");
        }
    }
}
