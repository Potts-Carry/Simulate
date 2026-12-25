//! An automatic crew that runs the aircraft's checklist on the bench.

use sim_aircraft_systems::Condition;
use sim_cockpit_page::{AutomaticCrew, NotDone, Outcome};

use super::*;

/// The aircraft of `package` on the bench, in the air, with the battery switched off.
fn without_battery(package: &Package) -> Bench {
    let equipment = Equipment::default()
        .with_package_dir(package.folder())
        .with_systems(Rc::new(OneBusMaker::of(&package.id)));
    let mut bench = Bench::new(equipment).unwrap();
    bench.take_aircraft(&package.id).unwrap();
    assert!(bench.work(BATTERY, ControlWork::ToDetent(0)));
    bench.fly(0.25, 0.25, cruise()).unwrap();
    assert_eq!(bench.signal(BUS_VOLTS), None);
    bench
}

fn half_a_second() -> TickSpan {
    TickSpan::from_ticks(TICKS_PER_SECOND / 2)
}

#[test]
fn a_crew_brings_the_bus_to_life_by_the_checklist_alone() {
    let package = Package::new("crew");
    let mut bench = without_battery(&package);
    let list = bench.checklists().first().unwrap().clone();
    assert_eq!(list.id, "before_start");
    let began = bench.flight.now();
    let mut crew = AutomaticCrew::new(list.clone(), half_a_second());
    bench.run_checklist(&mut crew, 0.25, cruise()).unwrap();
    // The hand moves the switch in the first frame, and the crew sees it moved after it.
    let seen = began.advanced(TickSpan::from_ticks(TICKS_PER_SECOND / 4));
    assert_eq!(crew.report().len(), 1);
    assert_eq!(crew.report()[0].outcome, Outcome::Done { at: seen });
    assert_eq!(bench.flight.now(), seen, "it flies no longer than it must");
    assert_eq!(bench.signal(BUS_VOLTS), Some(BUS_V));

    // Once more, there is nothing to do and no time goes by.
    let mut again = AutomaticCrew::new(list, half_a_second());
    bench.run_checklist(&mut again, 0.25, cruise()).unwrap();
    assert_eq!(again.report()[0].outcome, Outcome::AlreadySo { at: seen });
    assert_eq!(bench.flight.now(), seen);
}

#[test]
fn a_crew_finds_no_checklist_and_no_controls_in_an_aircraft_without_systems() {
    let package = Package::new("no_crew");
    let list = without_battery(&package).checklists()[0].clone();
    let mut bench = Bench::new(Equipment::default()).unwrap();
    assert!(bench.checklists().is_empty());
    let mut crew = AutomaticCrew::new(list, half_a_second());
    let refused = bench.run_checklist(&mut crew, 0.25, cruise());
    assert!(matches!(refused, Err(BenchError::NoSystems { .. })));
    assert!(crew.report().is_empty());
}

#[test]
fn a_crew_gives_up_what_it_knows_no_way_to_bring_about() {
    let package = Package::new("late_crew");
    let mut bench = without_battery(&package);
    let mut list = bench.checklists()[0].clone();
    // The list names no control for it, and by itself no motor runs on a dead bus.
    list.items[0].done_when = Condition::Is {
        name: FLAP_MOTOR.to_owned(),
        state: "running".to_owned(),
    };
    list.items[0].control = None;
    let mut crew = AutomaticCrew::new(list, half_a_second());
    let began = bench.flight.now();
    bench.run_checklist(&mut crew, 0.25, cruise()).unwrap();
    assert!(!crew.did_all());
    let gave_up = began.advanced(half_a_second());
    assert!(matches!(
        &crew.report()[0].outcome,
        Outcome::NotDone { at, why: NotDone::NoWay { .. } } if *at == gave_up
    ));
}
