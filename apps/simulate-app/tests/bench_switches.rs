//! The switches and dimmers of a 172S on the bench, worked by a program outside of the simulator.

use sim_aircraft_systems::Place;
use sim_core::{ControlInputs, ControlWork};
use simulate_app::{Equipment, bench::Bench};

/// The switches of the buses.
const SWITCHES: [&str; 3] = ["elec.battery", "elec.alternator", "elec.avionics"];
const OFF: ControlWork = ControlWork::ToDetent(0);
const ON: ControlWork = ControlWork::ToDetent(1);

/// Which of them are on, where the aircraft has them.
fn on(bench: &Bench) -> [Option<bool>; 3] {
    SWITCHES.map(|name| Some(bench.standing(name)?.at == Place::Detent(1)))
}

#[test]
fn the_bench_throws_the_switches_of_the_buses() -> Result<(), Box<dyn std::error::Error>> {
    let mut bench = Bench::new(Equipment::default())?;
    let after = |bench: &mut Bench, name: &str, work| {
        assert!(bench.work(name, work), "{name}");
        let level = ControlInputs::default();
        bench.fly(0.1, 0.05, level).map(|()| on(bench))
    };
    assert_eq!(on(&bench), [Some(true); 3]);
    let [battery, _, avionics] = SWITCHES;
    assert_eq!(
        after(&mut bench, avionics, OFF)?,
        [Some(true), Some(true), Some(false)]
    );
    assert_eq!(after(&mut bench, battery, OFF)?, [Some(false); 3]);
    // The battery half of the master leaves the alternator half off.
    assert_eq!(
        after(&mut bench, battery, ON)?,
        [Some(true), Some(false), Some(false)]
    );

    bench.park_at("KDOV")?;
    assert_eq!(on(&bench), [Some(false); 3], "cold on the ramp");
    assert!(!bench.work("elec.nothing", ON));
    bench.take_aircraft("c172p")?;
    assert_eq!(on(&bench), [None; 3]);
    assert!(!bench.work(battery, ON));
    Ok(())
}

#[test]
fn the_bench_turns_the_dimmers_of_the_lights() -> Result<(), Box<dyn std::error::Error>> {
    let mut bench = Bench::new(Equipment::default())?;
    let dimmers = ["elec.lighting.radio", "elec.lighting.panel"];
    let stand = |bench: &Bench| dimmers.map(|name| Some(bench.standing(name)?.at));
    assert_eq!(stand(&bench), [Some(Place::At(0.)); 2]);
    assert!(bench.work("elec.lighting.panel", ControlWork::To(40.)));
    bench.fly(0.1, 0.05, ControlInputs::default())?;
    assert_eq!(
        stand(&bench),
        [Some(Place::At(0.)), Some(Place::At(40.))],
        "each on its own"
    );
    bench.take_aircraft("c172p")?;
    assert_eq!(stand(&bench), [None; 2]);
    Ok(())
}
