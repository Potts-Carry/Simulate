//! What avionics installed in an aircraft ask of its systems.

use sim_avionics_bay::ServoReport;

use super::*;
use crate::tests::one_bus::steady::{ASKED_PITCH_DEG, Steady, SteadyMaker};
use crate::tests::one_bus::{FULL_PITCH_DEG, LAMP_ASK};

/// A flight in the air on the aircraft of `package`, whose systems step with the flight
/// model, 120 times a second, beside avionics that step 20 times a second. They ask for
/// the lamp with `lamp`, and for a nose-up attitude, from half a second of flight to one
/// second, from one and a half to two, and so on.
fn asking(package: &Package, lamp: f64) -> Flight {
    let mut flight = package.simulator(OneBusMaker::of(&package.id));
    let avionics = SteadyMaker::every(&package.id, model_steps(6)).asking(lamp);
    flight.equip(vec![Rc::new(avionics)]).unwrap();
    package.fly_in(&mut flight).unwrap();
    flight
}

/// The report of servos that have power and put `pitch_effort` into the pitch.
fn powered(pitch_effort: f64) -> ServoReport {
    ServoReport {
        ready: true,
        pitch_effort,
        trim_failed: false,
    }
}

#[test]
fn what_avionics_ask_stands_until_they_ask_again() {
    let package = Package::new("asked");
    let mut flight = asking(&package, 1.0);
    let effort = ASKED_PITCH_DEG / FULL_PITCH_DEG;
    assert!(flight.avionics_can_fly(), "the systems have servos");
    assert_eq!(flight.servo_report(), Some(powered(0.0)));

    // The avionics ask at the end of this half second, after the systems' last step in it.
    fly(&mut flight, 0.5, 0.25);
    assert_eq!(flight.signal(TEST_LAMP), Some(0.0));
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(flight.signal(TEST_LAMP), Some(1.0));
    assert_eq!(flight.servo_report(), Some(powered(effort)));
    let set = Steady::of(flight.avionics().unwrap());
    assert_eq!(set.kept.servos, powered(effort), "the avionics read it");

    // They stop asking at the end of this quarter second.
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(flight.signal(TEST_LAMP), Some(1.0));
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(flight.signal(TEST_LAMP), Some(0.0));
    assert_eq!(flight.servo_report(), Some(powered(0.0)));
}

#[test]
fn what_is_asked_without_power_does_nothing() {
    let package = Package::new("asked_dead");
    let mut flight = asking(&package, 1.0);
    assert!(flight.switch_systems_fault(DEAD_BATTERY, true));
    fly(&mut flight, 0.75, 0.25);
    assert_eq!(flight.signal(TEST_LAMP), Some(0.0));
    assert_eq!(flight.servo_report(), Some(ServoReport::default()));
}

#[test]
fn what_was_asked_goes_with_the_avionics() {
    let package = Package::new("asked_gone");
    let mut flight = asking(&package, 1.0);
    fly(&mut flight, 0.75, 0.25);
    assert_eq!(flight.signal(TEST_LAMP), Some(1.0));
    flight.equip(Vec::new()).unwrap();
    assert!(flight.avionics().is_none());
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(flight.signal(TEST_LAMP), Some(0.0));
    assert_eq!(flight.servo_report(), Some(powered(0.0)));
}

#[test]
fn a_value_that_cannot_be_refuses_the_step_by_its_name() {
    // Not a number, and no place in the list of the two states.
    for (test, lamp) in [("asked_nan", f64::NAN), ("asked_place", 2.0)] {
        let package = Package::new(test);
        let mut flight = asking(&package, lamp);
        fly(&mut flight, 0.5, 0.25);
        let refused = flight
            .advance_by(0.25, cruise(), SimTimeScale::RealTime)
            .unwrap_err();
        let fault = fault_of(&refused);
        assert!(matches!(fault, SystemsError::Asked { .. }), "{fault}");
        let told = chain(&refused);
        assert!(told.contains(LAMP_ASK), "{told}");
    }
}
