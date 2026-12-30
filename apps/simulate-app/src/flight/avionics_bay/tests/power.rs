//! What installed avionics hear of their power in an aircraft that nobody equips with systems.

use sim_aircraft_systems::conventional::Supply;
use sim_avionics_bay::{Signal, Untold, Why};
use sim_core::{ControlWork, CrewAction};
use sim_scenery::{AerodromeId, OsmAerodromeDiagram};
use winit::keyboard::KeyCode;

use super::*;
use crate::keyboard::auxiliary;
use crate::tests::one_bus::steady::{Kept, Steady, SteadyMaker, fifty_hz};
use crate::tests::one_bus::{OneBusMaker, SIGNALS};

const TAILS: [&str; 2] = ["n642sp", "n172sp"];
const MASTER: KeyCode = KeyCode::Digit6;
const ALTERNATOR: KeyCode = KeyCode::Digit7;
const AVIONICS: KeyCode = KeyCode::Digit8;

/// A flight in the air whose `aircraft` has avionics that read the buses and the battery.
fn reading(aircraft: &str) -> Flight {
    let maker = SteadyMaker::every(aircraft, fifty_hz()).wanting(Supply::signals().to_vec());
    let mut flight = Flight::new().unwrap();
    flight.equip(vec![Rc::new(maker)]).unwrap();
    flight
}

/// The 172S under the livery `tail`, with such avionics.
fn reading_172s(tail: &str) -> Flight {
    let mut flight = reading("c172s");
    flight.select_livery("c172s", tail).unwrap();
    flight.restart().unwrap();
    flight
}

/// Strikes `code` with Shift held. Returns whether it is a key of the aircraft's switches.
fn strike(flight: &mut Flight, code: KeyCode) -> bool {
    let taken = auxiliary::key(flight, code, true, true, false);
    auxiliary::key(flight, code, true, false, false);
    taken
}

/// The same, and what the avionics read a moment later.
fn after(flight: &mut Flight, code: KeyCode) -> [f64; 5] {
    assert!(strike(flight, code), "{code:?}");
    fly(flight, 0.1, 0.05);
    read(flight)
}

fn kept(flight: &Flight) -> Kept {
    Steady::of(flight.avionics().unwrap()).kept.clone()
}

/// Turns the dimmer `name` up to `percent`, and what the avionics read a moment later.
fn turned(flight: &mut Flight, name: &str, percent: f64) -> [f64; 5] {
    let id = flight.control_called(name).unwrap();
    assert!(flight.work(CrewAction::WorkControl {
        panel_id: id.panel,
        control_id: id.control,
        work: ControlWork::To(percent),
    }));
    fly(flight, 0.1, 0.05);
    read(flight)
}

/// The volts of the main and the avionics bus, the amps into the battery, and the volts that
/// light the avionics and the instruments.
fn read(flight: &Flight) -> [f64; 5] {
    let read = kept(flight).read;
    <[Option<f64>; 5]>::try_from(read)
        .unwrap()
        .map(Option::unwrap)
}

fn untold(flight: &Flight) -> Vec<(Signal, Why)> {
    let untold = flight.untold_signals();
    let with_reason = |untold: &Untold| (untold.wanted.clone(), untold.why());
    untold.iter().map(with_reason).collect()
}

/// The reasons of avionics that are told none of them.
fn all_untold() -> Vec<(Signal, Why)> {
    Supply::signals()
        .map(|signal| (signal, Why::NoSuchName))
        .to_vec()
}

fn regulated(volts: f64) -> bool {
    (28.0..=28.5).contains(&volts)
}

/// The battery's own voltage, less what the load takes of it.
fn on_battery(volts: f64) -> bool {
    (23.5..24.0).contains(&volts)
}

#[test]
fn avionics_of_either_172s_hear_the_switches_of_the_crew() {
    for tail in TAILS {
        let mut flight = reading_172s(tail);
        assert_eq!(untold(&flight), [], "{tail}");
        fly(&mut flight, 1.0, 0.25);
        let [main, avionics, amps, lights @ ..] = read(&flight);
        assert!(regulated(main) && avionics == main && amps > 0.0, "{tail}");
        assert_eq!(lights, [0.0; 2], "{tail}: nobody turned a dimmer up");
        let log = kept(&flight).log;
        let fed = |told: &Vec<Option<f64>>| told[..2].iter().all(|v| v.is_some_and(regulated));
        assert!(log.iter().all(fed), "{tail}: from the first step on");

        let [main, avionics, ..] = after(&mut flight, AVIONICS);
        assert!(
            regulated(main) && avionics == 0.0,
            "{tail}: {main} {avionics}"
        );
        let [main, avionics, ..] = after(&mut flight, AVIONICS);
        assert!(regulated(main) && avionics == main, "{tail}");

        let [main, avionics, amps, ..] = after(&mut flight, ALTERNATOR);
        assert!(on_battery(main) && avionics == main, "{tail}: {main}");
        assert!(amps < 0.0, "{tail}: {amps}");
        assert!(regulated(after(&mut flight, ALTERNATOR)[0]), "{tail}");

        assert_eq!(after(&mut flight, MASTER), [0.0; 5], "{tail}");
        let [main, avionics, ..] = after(&mut flight, MASTER);
        assert!(regulated(main) && avionics == main, "{tail}");
    }
}

#[test]
fn avionics_of_either_172s_hear_how_far_each_dimmer_is_turned_up() {
    for tail in TAILS {
        let mut flight = reading_172s(tail);
        fly(&mut flight, 1.0, 0.25);
        let [main, .., radio, panel] = turned(&mut flight, "elec.lighting.radio", 50.0);
        assert!(regulated(main), "{tail}: {main}");
        assert_eq!([radio, panel], [main / 2.0, 0.0], "{tail}");
        let [main, .., radio, panel] = turned(&mut flight, "elec.lighting.panel", 100.0);
        assert_eq!([radio, panel], [main / 2.0, main], "{tail}");

        let [main, avionics, _, lights @ ..] = after(&mut flight, AVIONICS);
        assert_eq!((avionics, lights), (0.0, [main / 2.0, main]), "{tail}");
        let [main, _, _, lights @ ..] = after(&mut flight, ALTERNATOR);
        assert!(on_battery(main) && lights == [main / 2.0, main], "{tail}");
        assert_eq!(after(&mut flight, MASTER), [0.0; 5], "{tail}");
    }
}

#[test]
fn a_flight_from_a_cold_ramp_begins_without_power() {
    let field = OsmAerodromeDiagram::builtin(AerodromeId::NewarkKewr).unwrap();
    for tail in TAILS {
        let mut flight = reading_172s(tail);
        flight
            .spawn_at_aerodrome(&field, 0, SpawnMode::Ramp)
            .unwrap();
        let still = ControlInputs::default();
        let wait = |flight: &mut Flight| {
            flight
                .advance_by(0.1, still, SimTimeScale::RealTime)
                .unwrap();
            read(flight)
        };
        assert_eq!(wait(&mut flight), [0.0; 5], "{tail}");
        assert!(strike(&mut flight, MASTER));
        let [main, avionics, amps, ..] = wait(&mut flight);
        assert!(on_battery(main) && avionics == 0.0 && amps < 0.0, "{tail}");
        assert!(strike(&mut flight, AVIONICS));
        let [main, avionics, ..] = wait(&mut flight);
        assert!(on_battery(main) && avionics == main, "{tail}");

        flight
            .spawn_at_aerodrome(&field, 0, SpawnMode::Threshold)
            .unwrap();
        let [main, avionics, ..] = wait(&mut flight);
        assert!(main > 23.0 && avionics == main, "{tail}: the engine runs");
    }
}

#[test]
fn a_flight_taken_back_has_the_buses_as_they_were() {
    let mut flight = reading_172s("n642sp");
    fly(&mut flight, 6.0, 0.25);
    assert!(strike(&mut flight, AVIONICS));
    fly(&mut flight, 2.0, 0.25);
    let live = (kept(&flight), flight.vehicle_state());
    assert_eq!(live.0.read[1], Some(0.0));

    // Back to before the switch was thrown, and through the same flight again.
    let back_s = flight.rewind_by_seconds(4.0).unwrap();
    assert!(back_s > 2.0, "{back_s}");
    let mut again = |from_s: f64| {
        fly(&mut flight, from_s - 2.0, 0.25);
        assert!(regulated(read(&flight)[1]), "it is on again");
        assert!(strike(&mut flight, AVIONICS));
        fly(&mut flight, 2.0, 0.25);
        (kept(&flight), flight.vehicle_state())
    };
    assert_eq!(again(back_s), live, "bit for bit");

    // Back to after it was thrown: it stays off.
    let back_s = flight.rewind_by_seconds(1.0).unwrap();
    fly(&mut flight, back_s, 0.25);
    assert_eq!((kept(&flight), flight.vehicle_state()), live);
}

#[test]
fn another_aircraft_tells_nothing_of_the_kind() {
    for vehicle in [
        FreeFlightVehicle::JsbsimC172p,
        FreeFlightVehicle::JsbsimP38g,
    ] {
        let mut flight = reading(vehicle.aircraft_id().unwrap());
        flight.select_vehicle(vehicle).unwrap();
        fly(&mut flight, 0.5, 0.25);
        assert_eq!(kept(&flight).named, 0, "{vehicle:?}");
        assert_eq!(untold(&flight), all_untold(), "{vehicle:?}");
        assert_eq!(kept(&flight).read, [None; 5], "{vehicle:?}");
        for code in [MASTER, ALTERNATOR, AVIONICS] {
            assert!(!strike(&mut flight, code), "{vehicle:?} {code:?}");
        }
    }
}

/// The mission flies a 172S whose flight model has none of the switches.
#[test]
fn keys_of_switches_that_are_not_there_go_on_to_the_next_that_wants_them() {
    let mut flight = Flight::new().unwrap();
    let mission = FreeFlightVehicle::C172Mission;
    flight.select_vehicle(mission).unwrap();
    for code in [MASTER, ALTERNATOR, AVIONICS] {
        assert!(!strike(&mut flight, code), "{code:?}");
    }
}

#[test]
fn a_172s_with_systems_of_its_own_tells_their_signals_alone() {
    let mut flight = reading_172s("n642sp");
    let systems = Rc::new(OneBusMaker::of("c172s").stepping_every(fifty_hz()));
    flight.equip_systems(vec![systems]).unwrap();
    fly(&mut flight, 0.5, 0.25);
    assert_eq!(kept(&flight).named, SIGNALS.len());
    assert_eq!(untold(&flight), all_untold());
    assert!(!strike(&mut flight, AVIONICS), "it has switches of its own");
}
