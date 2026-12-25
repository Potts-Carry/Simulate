//! An aircraft's systems on a whole flight.

mod asked;
mod crew;
mod read;
mod rewound;
mod roles;

use std::rc::Rc;

use sim_aircraft_systems::InstallationError;
use sim_core::{IcingSeed, TICKS_PER_SECOND, TickSpan, VehicleState};
use sim_scenario::SimTimeScale;

use super::*;
use crate::bench::{Bench, BenchError};
use crate::equipment::Equipment;
use crate::flight::SpawnMode;
use crate::tests::one_bus::hangar::{Package, cruise, fly};
use crate::tests::one_bus::{
    BATTERY, BUS_V, BUS_VOLTS, CONTROLS, DEAD_BATTERY, FLAP_BREAKER, FLAP_COMMAND, FLAP_MOTOR,
    FLAP_POSITION, FLAPS, OneBusMaker, PITOT_HEAT, PRESSES, SIGNALS, STEPS, TEST_BUTTON, TEST_LAMP,
    TRIPS_AFTER_S, model_steps,
};
use crate::vehicles::FreeFlightVehicle;

/// What a hand does with the control called `control`.
fn action(flight: &Flight, control: &str, work: ControlWork) -> CrewAction {
    let id = flight.control_called(control).unwrap();
    CrewAction::WorkControl {
        panel_id: id.panel,
        control_id: id.control,
        work,
    }
}

/// Has the crew work the control called `control` from the aircraft's next step on.
fn work(flight: &mut Flight, control: &str, work: ControlWork) {
    let action = action(flight, control, work);
    assert!(flight.work(action), "{control}");
}

/// The detent the control called `control` stands at.
fn detent(flight: &Flight, control: &str) -> u8 {
    let id = flight.control_called(control).unwrap();
    flight.fitted().unwrap().positions().detent(id).unwrap()
}

fn block(flight: &Flight) -> &PlantBlock {
    let Mode::Free { world, .. } = &flight.mode else {
        panic!("a free flight");
    };
    world.session().unwrap().block()
}

/// What the systems hold the flight model's flap command to.
fn held(flight: &Flight) -> Vec<Option<f64>> {
    let model = block(flight).plant().open_fdm().unwrap();
    model.held_wired().to_vec()
}

/// What the systems tell and where the controls stand, to the bit.
type Told = (Vec<Option<u64>>, Vec<Option<Standing>>);

fn told(flight: &Flight) -> Told {
    let signals = SIGNALS.iter();
    let controls = CONTROLS.iter();
    (
        signals
            .map(|name| flight.signal(name).map(f64::to_bits))
            .collect(),
        controls
            .map(|name| flight.standing(flight.control_called(name)?))
            .collect(),
    )
}

/// Everything of a flight that its systems touch, to compare two moments bit for bit.
#[derive(Debug, PartialEq)]
struct Seen {
    motion: VehicleState,
    told: Told,
    held: Vec<Option<u64>>,
}

fn seen(flight: &Flight) -> Seen {
    Seen {
        motion: flight.vehicle_state(),
        told: told(flight),
        held: held(flight)
            .into_iter()
            .map(|held| held.map(f64::to_bits))
            .collect(),
    }
}

/// Everything an error tells, with what it comes from.
fn chain(err: &dyn std::error::Error) -> String {
    let mut told = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        told.push_str(": ");
        told.push_str(&cause.to_string());
        source = cause.source();
    }
    told
}

/// Why the systems refused a flight.
fn fault_of(refused: &AppSimError) -> &SystemsError {
    let AppSimError::Systems { fault, .. } = refused else {
        panic!("{refused}");
    };
    fault
}

#[test]
fn the_systems_are_in_a_flight_from_its_first_instant() {
    let package = Package::new("first");
    let mut flight = package.airborne(OneBusMaker::of(&package.id));
    // In the air the aircraft runs: nothing has stepped, and the bus is live.
    assert_eq!(flight.signal(BUS_VOLTS), Some(BUS_V));
    assert_eq!(flight.signal(STEPS), Some(0.0));
    let flaps = flight.signal(FLAP_POSITION);
    assert_eq!(
        flaps,
        Some(0.0),
        "read from the flight model as it was set up"
    );
    assert_eq!(detent(&flight, BATTERY), 1);
    assert_eq!(held(&flight), [None]);
    assert_eq!(flight.signal("no.such.signal"), None);

    let (_, dover) = sim_scenery::builtin_airport_database()
        .by_code("KDOV")
        .unwrap();
    flight
        .spawn_at_airport_record(dover, 0, SpawnMode::Ramp)
        .unwrap();
    assert_eq!(flight.signal(BUS_VOLTS), None, "cold and dark");
    assert_eq!(flight.signal(TEST_LAMP), Some(0.0));
    assert_eq!(detent(&flight, BATTERY), 0);
    work(&mut flight, BATTERY, ControlWork::ToDetent(1));
    assert_eq!(detent(&flight, BATTERY), 0, "from the next step on");
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(flight.signal(BUS_VOLTS), Some(BUS_V));
    assert_eq!(flight.signal(STEPS), Some(30.0));
}

#[test]
fn the_systems_keep_to_the_flight_model_whatever_the_frames() {
    let package = Package::new("frames");
    let mut flights = Vec::new();
    for frame_s in [0.2, 0.025] {
        let mut flight = package.airborne(OneBusMaker::of(&package.id));
        fly(&mut flight, 1.0, frame_s);
        work(&mut flight, FLAPS, ControlWork::ToDetent(1));
        fly(&mut flight, 1.4, frame_s);
        assert_eq!(flight.signal(FLAP_MOTOR), Some(1.0));
        let running = told(&flight);
        fly(&mut flight, 0.2, frame_s);
        let breaker = detent(&flight, FLAP_BREAKER);
        assert_eq!(breaker, 0, "it trips after {TRIPS_AFTER_S} s");
        assert_eq!(flight.signal(STEPS), Some(312.0));
        flights.push((running, told(&flight)));
    }
    assert_eq!(flights[0], flights[1]);
}

#[test]
fn the_bench_works_the_cockpit_as_a_guard_and_a_spring_allow() {
    let package = Package::new("bench");
    let equipment = Equipment::default()
        .with_package_dir(package.folder())
        .with_systems(Rc::new(OneBusMaker::of(&package.id)));
    let mut bench = Bench::new(equipment).unwrap();
    let on = ControlWork::ToDetent(1);
    assert!(!bench.work(BATTERY, on), "no systems in this aircraft");
    assert_eq!(bench.standing(BATTERY), None);
    let missing = bench.take_aircraft("no_such_aircraft");
    assert!(matches!(missing, Err(BenchError::NoAircraft { .. })));
    bench.take_aircraft(&package.id).unwrap();
    assert_eq!(bench.aircraft(), package.id);
    let stands = |bench: &Bench, control: &str| {
        let standing = bench.standing(control).unwrap();
        (standing.at, standing.guard_open)
    };
    let frame = |bench: &mut Bench| bench.fly(0.25, 0.25, cruise()).unwrap();

    // The cover keeps the switch where it is, and shuts over `off` alone.
    assert!(
        bench.work(PITOT_HEAT, on),
        "taken, for the cockpit to refuse"
    );
    frame(&mut bench);
    assert_eq!(stands(&bench, PITOT_HEAT), (Place::Detent(0), false));
    bench.work(PITOT_HEAT, ControlWork::Guard { open: true });
    bench.work(PITOT_HEAT, on);
    frame(&mut bench);
    assert_eq!(stands(&bench, PITOT_HEAT), (Place::Detent(1), true));
    bench.work(PITOT_HEAT, ControlWork::Guard { open: false });
    frame(&mut bench);
    assert_eq!(stands(&bench, PITOT_HEAT), (Place::Detent(0), false));

    // The button stays down while a hand holds it.
    bench.work(TEST_BUTTON, on);
    frame(&mut bench);
    assert_eq!(stands(&bench, TEST_BUTTON).0, Place::Detent(1));
    assert_eq!(bench.signal(TEST_LAMP), Some(1.0));
    bench.work(TEST_BUTTON, ControlWork::Release);
    frame(&mut bench);
    assert_eq!(stands(&bench, TEST_BUTTON).0, Place::Detent(0));
    assert_eq!(bench.signal(TEST_LAMP), Some(0.0));

    let battery = |active| {
        vec![Fault {
            id: DEAD_BATTERY.to_owned(),
            name: "Battery dead".to_owned(),
            active,
        }]
    };
    assert_eq!(bench.systems_faults(), battery(false));
    assert!(!bench.switch_systems_fault("another", true));
    assert!(bench.switch_systems_fault(DEAD_BATTERY, true));
    assert_eq!(
        bench.signal(BUS_VOLTS),
        Some(BUS_V),
        "from the next step on"
    );
    frame(&mut bench);
    assert_eq!(bench.signal(BUS_VOLTS), None);
    assert_eq!(bench.systems_faults(), battery(true));
}

#[test]
fn heat_without_power_melts_no_ice() {
    let package = Package::new("ice");
    let mut flight = package.airborne(OneBusMaker::of(&package.id));
    // High up, where the air is far below freezing.
    flight
        .spawn_airborne_at(39.13, -75.47, 6_000.0, 90.0)
        .unwrap();
    block(&flight).queue_icing_seed(IcingSeed {
        pitot_blockage: 0.8,
        ..IcingSeed::default()
    });
    let blocked = |flight: &Flight| block(flight).latest_icing().pitot_blockage;
    work(&mut flight, BATTERY, ControlWork::ToDetent(0));
    work(&mut flight, PITOT_HEAT, ControlWork::Guard { open: true });
    work(&mut flight, PITOT_HEAT, ControlWork::ToDetent(1));
    // The keys that heat the probe of an aircraft without systems reach nothing here.
    let keyed = flight.toggle_pitot_heat() || flight.toggle_pitot_heat();
    assert!(keyed);
    fly(&mut flight, 2.0, 0.25);
    assert_eq!(detent(&flight, PITOT_HEAT), 1);
    let cold = blocked(&flight);
    assert!(cold > 0.8 - 1e-9, "the switch is on a dead bus: {cold}");
    work(&mut flight, BATTERY, ControlWork::ToDetent(1));
    fly(&mut flight, 1.0, 0.25);
    let heated = blocked(&flight);
    assert!(heated < cold - 0.2, "a second of heat: {cold} to {heated}");
}

#[test]
fn systems_that_cannot_be_flown_refuse_the_flight_with_the_reason() {
    let package = Package::new("refused");
    let refusal = |maker: OneBusMaker| {
        let mut flight = package.simulator(maker);
        let refused = package.fly_in(&mut flight).unwrap_err();
        // The flight that was flown goes on, in the aircraft it was flown in.
        fly(&mut flight, 0.25, 0.25);
        assert!(flight.control_called(BATTERY).is_none());
        assert!(chain(&refused).contains(&package.id), "{refused}");
        refused
    };
    let maker = || OneBusMaker::of(&package.id);

    let unknown = refusal(maker().reading("systems/no-such-gauge"));
    assert!(matches!(fault_of(&unknown), SystemsError::Model(_)));
    let told = chain(&unknown);
    assert!(told.contains("systems/no-such-gauge"), "{told}");

    // One and a half steps of the flight model, and no time at all.
    let uneven = refusal(maker().stepping_every(TickSpan::from_ticks(TICKS_PER_SECOND / 80)));
    let fault = fault_of(&uneven);
    assert!(matches!(fault, SystemsError::Period { .. }), "{fault}");
    let never = refusal(maker().stepping_every(TickSpan::ZERO));
    let fault = fault_of(&never);
    let no_period = SystemsError::Installation(InstallationError::NoPeriod);
    assert_eq!(fault.to_string(), no_period.to_string());
    assert!(chain(&never).contains("no time"), "{}", chain(&never));

    let unbuilt = refusal(maker().that_cannot("its data does not hold together"));
    let told = chain(&unbuilt);
    assert!(told.contains("its data does not hold together"), "{told}");
}

#[test]
fn a_maker_equips_the_aircraft_it_builds_and_no_other() {
    let mut flight = Flight::new().unwrap();
    flight
        .equip_systems(vec![Rc::new(OneBusMaker::of("another_aircraft"))])
        .unwrap();
    assert!(flight.control_called(BATTERY).is_none());
    assert!(flight.signal(BUS_VOLTS).is_none());
    assert!(flight.systems_faults().is_empty());
    assert!(!flight.switch_systems_fault(DEAD_BATTERY, true));
    flight.take_hands_off();
    fly(&mut flight, 0.25, 0.25);

    // The Cessna 172 flies on a flight chain, whose model has no properties to read and
    // hold by name.
    flight
        .select_vehicle(FreeFlightVehicle::JsbsimC172p)
        .unwrap();
    let maker = OneBusMaker::of("c172p").stepping_every(flight.mode.period());
    let refused = flight.equip_systems(vec![Rc::new(maker)]).unwrap_err();
    let fault = fault_of(&refused);
    assert!(matches!(fault, SystemsError::NoModel), "{fault}");
}

#[test]
fn a_value_the_flight_model_cannot_take_refuses_the_step() {
    let package = Package::new("nan");
    let maker = OneBusMaker::of(&package.id).driving_flaps_to(f64::NAN);
    let mut flight = package.airborne(maker);
    fly(&mut flight, 0.5, 0.25);
    work(&mut flight, FLAPS, ControlWork::ToDetent(1));
    let refused = flight
        .advance_by(0.25, cruise(), SimTimeScale::RealTime)
        .unwrap_err();
    assert!(matches!(fault_of(&refused), SystemsError::Model(_)));
    let told = chain(&refused);
    assert!(told.contains(FLAP_COMMAND), "{told}");
}

#[test]
fn a_signal_told_as_no_number_refuses_the_flight_or_the_step() {
    let package = Package::new("told");
    let names_the_bus = |refused: &AppSimError| {
        let fault = fault_of(refused);
        assert!(matches!(fault, SystemsError::Signal { .. }), "{fault}");
        let told = chain(refused);
        assert!(told.contains(BUS_VOLTS), "{told}");
    };
    // In the air the aircraft runs, so the bus is told when the systems begin.
    let mut flight = package.simulator(OneBusMaker::of(&package.id).breaking_at_step(0));
    names_the_bus(&package.fly_in(&mut flight).unwrap_err());

    // Systems that go wrong in flight fail the step they go wrong at, and not one before.
    let mut flight = package.airborne(OneBusMaker::of(&package.id).breaking_at_step(60));
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(flight.signal(BUS_VOLTS), Some(BUS_V));
    assert_eq!(flight.signal(STEPS), Some(30.0));
    let refused = flight
        .advance_by(0.5, cruise(), SimTimeScale::RealTime)
        .unwrap_err();
    names_the_bus(&refused);
}

#[test]
fn a_press_shorter_than_a_step_of_the_systems_is_not_lost() {
    let package = Package::new("press");
    let slow = OneBusMaker::of(&package.id).stepping_every(model_steps(7));
    let mut flight = package.airborne(slow);
    fly(&mut flight, 0.5, 0.25);
    // Down and up in one instant.
    work(&mut flight, TEST_BUTTON, ControlWork::ToDetent(1));
    work(&mut flight, TEST_BUTTON, ControlWork::Release);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(flight.signal(PRESSES), Some(1.0));
    assert_eq!(detent(&flight, TEST_BUTTON), 0);
    assert_eq!(flight.signal(TEST_LAMP), Some(0.0));
    // Down for one step of the flight model, of which the systems make every seventh.
    let up = action(&flight, TEST_BUTTON, ControlWork::Release);
    let one_step_on = flight.now().advanced(model_steps(1));
    work(&mut flight, TEST_BUTTON, ControlWork::ToDetent(1));
    assert!(flight.work_at(one_step_on, up));
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(flight.signal(PRESSES), Some(2.0));
    assert_eq!(detent(&flight, TEST_BUTTON), 0);
    assert_eq!(flight.signal(TEST_LAMP), Some(0.0));
}

#[test]
fn systems_receive_the_selected_tail_when_a_flight_begins() {
    use sim_aircraft_systems::{Installation, SystemsMaker, Tail};

    struct Probe;
    impl SystemsMaker for Probe {
        fn builds(&self, aircraft: &str) -> bool {
            aircraft == "c172s"
        }

        fn install(&self, _: &str, _: &FlightStart) -> Result<Installation, InstallationError> {
            panic!("a selected livery should reach the maker")
        }

        fn install_for_tail(
            &self,
            tail: &Tail<'_>,
            _: &FlightStart,
        ) -> Result<Installation, InstallationError> {
            Err(InstallationError::Maker(format!(
                "{}/{}/{}",
                tail.aircraft, tail.livery, tail.registration
            )))
        }
    }

    for livery in ["n172sp", "n642sp"] {
        let mut flight = Flight::new().unwrap();
        flight.select_livery("c172s", livery).unwrap();
        let error = flight.equip_systems(vec![Rc::new(Probe)]).unwrap_err();
        let wanted = format!("c172s/{livery}/{}", livery.to_uppercase());
        assert!(chain(&error).contains(&wanted), "{error}");
    }
}
