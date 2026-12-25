//! An aircraft whose wiring names the engine that starter and cutoff commands reach.

use super::*;

const NAMED: &str = "propulsion/active_engine";

/// The starter and the cutoff of each engine.
#[derive(Clone, Copy)]
struct Flags {
    starter: [bool; 2],
    cutoff: [bool; 2],
}

/// Wires starter, cutoff and selector, in this order: the two commands reach the engine that
/// the last step named, and the selector then names the other one.
fn wire(block: &mut JsbsimFdmBlock) {
    let set = ["propulsion/starter_cmd", "propulsion/cutoff_cmd", NAMED];
    let set = set.map(str::to_owned);
    block.wire(&[NAMED.to_owned()], &set).unwrap();
}

/// Tells each engine its own flags at every second step.
fn run_told(block: &mut JsbsimFdmBlock, steps: usize, flags: Flags, controls: ControlInputs) {
    for _ in 0..steps {
        let second = block.wired()[0] == 1.0;
        let engine = usize::from(second);
        let number = |on: bool| Some(f64::from(u8::from(on)));
        block
            .hold_wired(&[
                number(flags.starter[engine]),
                number(flags.cutoff[engine]),
                number(!second),
            ])
            .unwrap();
        run(block, 1, controls);
        assert_eq!(block.wired()[0], f64::from(u8::from(!second)));
    }
}

#[test]
fn an_aircraft_that_names_the_engine_itself_starts_one_alone() {
    let mut block = twin_turbine(EngineStartMode::ColdAndDark, 0.0, 1.2192);
    wire(&mut block);
    let stages = [
        (240, [false, true], [true, true]),
        (600, [false, true], [true, false]),
        (120, [false, false], [true, false]),
    ];
    for (steps, starter, cutoff) in stages {
        run_told(&mut block, steps, Flags { starter, cutoff }, idle());
        let gauges = block.articulation().gauges;
        // Residual motion on the gear turns a stopped engine a little.
        assert!(gauges.engines[0].n2_pct < 0.1, "{:?}", gauges.engines[0]);
        assert!(gauges.engines[1].n2_pct > 15.0, "{:?}", gauges.engines[1]);
    }
    let gauges = block.articulation().gauges;
    assert!(!gauges.engines[0].running && gauges.engines[0].fuel_flow_gph == 0.0);
    assert!(gauges.engines[1].running && gauges.engines[1].n2_pct >= 60.0);
}

#[test]
fn an_aircraft_that_names_the_engine_itself_cuts_one_alone_whatever_the_host_asks() {
    let mut block = twin_turbine(EngineStartMode::Running, 100.0, 1_000.0);
    wire(&mut block);
    // The host asks for the other engine to be cut. The aircraft's own word goes.
    block.set_system_controls(SystemControls {
        fuel_cutoff_engines: Some([false, true, false, false]),
        ..SystemControls::running_defaults()
    });
    let flags = Flags {
        starter: [false, false],
        cutoff: [true, false],
    };
    let half = ControlInputs {
        throttle: 0.5,
        ..idle()
    };
    run_told(&mut block, 240, flags, half);
    let gauges = block.articulation().gauges;
    assert!(!gauges.engines[0].running && gauges.engines[0].fuel_flow_gph == 0.0);
    assert!(gauges.engines[1].running && gauges.engines[1].fuel_flow_gph > 0.0);
}
