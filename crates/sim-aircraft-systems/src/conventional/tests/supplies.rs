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

/// The lines of both lights with the dimmers so far up, in per cent.
fn lines(gauges: &EngineGauges, switches: [bool; 3], dimmers: [f64; 2]) -> [Option<f64>; 2] {
    let mut sys = with_switches(switches);
    [
        sys.auxiliary.radio_light_percent,
        sys.auxiliary.panel_light_percent,
    ] = dimmers;
    let [.., radio, panel] = Supply::of(gauges, &sys).told();
    [radio, panel]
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
            quantity("elec.lighting.radio.voltage", "V"),
            quantity("elec.lighting.panel.voltage", "V"),
        ]
    );
    let supply = Supply {
        main_v: Some(28.),
        avionics_v: Some(0.),
        battery_a: None,
        radio_light_v: Some(7.),
        panel_light_v: Some(14.),
    };
    let told = [Some(28.), Some(0.), None, Some(7.), Some(14.)];
    assert_eq!(supply.told(), told);
}

#[test]
fn a_bus_switched_off_has_no_volts_and_an_unknown_one_no_value() {
    let cruise = engines(2400., 65.);
    let told = |gauges: &EngineGauges, switches| -> [Option<f64>; 3] {
        let [main, avionics, amps, lights @ ..] =
            Supply::of(gauges, &with_switches(switches)).told();
        assert_eq!(lights, [Some(0.); 2], "both dimmers are turned down");
        [main, avionics, amps]
    };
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

/// Ahead of the avionics switch, as figure 7-7 of 172SPHUS05 has the instrument lights.
#[test]
fn a_line_of_lights_has_the_volts_of_the_main_bus_as_far_as_it_is_turned_up() {
    let cruise = engines(2400., 65.);
    for avionics in [true, false] {
        let lit = |dimmers| lines(&cruise, [true, true, avionics], dimmers);
        assert_eq!(lit([0., 100.]), [Some(0.), Some(28.5)]);
        assert_eq!(lit([50., 25.]), [Some(14.25), Some(7.125)]);
    }
    assert_eq!(
        lines(&cruise, [false, true, true], [100.; 2]),
        [Some(0.); 2],
        "the bus is dead"
    );
    let silent = EngineGauges::default();
    assert_eq!(
        lines(&silent, [true; 3], [0., 50.]),
        [Some(0.), None],
        "nobody knows the volts of the bus"
    );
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
