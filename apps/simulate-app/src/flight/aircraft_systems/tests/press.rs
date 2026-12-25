//! Presses shorter than a step of installed avionics.

use sim_avionics_bay::Signal;

use super::read::{beside, kept};
use super::*;
use crate::tests::one_bus::steady::{SteadyMaker, fifty_hz};

/// A flight whose avionics step every `period` and read the lamp that the button lights.
fn watching(package: &Package, period: TickSpan) -> Flight {
    let lamp = Signal::state(TEST_LAMP, &["dark", "lit"]);
    let maker = SteadyMaker::every(&package.id, period).wanting(vec![lamp]);
    beside(package, true, maker)
}

/// The lamp as each step of the avionics from the `first` on found it.
fn lit_from(flight: &Flight, first: usize) -> Vec<bool> {
    let log = kept(flight).log;
    let steps = log.iter().skip(first);
    steps.map(|read| read[0] == Some(1.0)).collect()
}

fn press(flight: &mut Flight) {
    work(flight, TEST_BUTTON, ControlWork::ToDetent(1));
    work(flight, TEST_BUTTON, ControlWork::Release);
}

#[test]
fn avionics_slower_than_the_systems_read_every_press() {
    // The systems step with the flight model, and the avionics at every sixth step.
    let package = Package::new("tap");
    let mut flight = watching(&package, model_steps(6));
    fly(&mut flight, 0.25, 0.25);
    press(&mut flight);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(lit_from(&flight, 5), [true, false, false, false, false]);
    assert_eq!(detent(&flight, TEST_BUTTON), 0);

    // Two presses in one instant are two presses to the avionics.
    press(&mut flight);
    press(&mut flight);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(lit_from(&flight, 10), [true, false, true, false, false]);
    assert_eq!(flight.signal(PRESSES), Some(3.0));
}

#[test]
fn avionics_at_fifty_hertz_read_a_press_wherever_it_falls() {
    let package = Package::new("tap50");
    let mut flight = watching(&package, fifty_hz());
    fly(&mut flight, 0.25, 0.25);
    // A step of the flight model is no whole part of one of the avionics.
    for after in 0..12 {
        let before = kept(&flight).log.len();
        let down = action(&flight, TEST_BUTTON, ControlWork::ToDetent(1));
        let up = action(&flight, TEST_BUTTON, ControlWork::Release);
        let at = flight.now().advanced(model_steps(after));
        assert!(flight.work_at(at, down));
        assert!(flight.work_at(at.advanced(model_steps(1)), up));
        fly(&mut flight, 0.25, 0.25);
        let lit = lit_from(&flight, before);
        assert_eq!(
            lit.iter().filter(|lit| **lit).count(),
            1,
            "{after}: {lit:?}"
        );
        assert_eq!(detent(&flight, TEST_BUTTON), 0);
    }
}

#[test]
fn a_press_that_waits_for_the_avionics_goes_back_with_the_flight() {
    // The avionics step every 0.6 s, so a press after 1.3 s is held until 1.8 s. The flight
    // can be taken back to every half second.
    let package = Package::new("tapback");
    let mut flight = watching(&package, model_steps(72));
    fly(&mut flight, 1.0, 0.25);
    let at = flight.now().advanced(model_steps(36));
    for work in [ControlWork::ToDetent(1), ControlWork::Release] {
        let work = action(&flight, TEST_BUTTON, work);
        assert!(flight.work_at(at, work));
    }
    fly(&mut flight, 2.0, 0.25);
    let live = (seen(&flight), kept(&flight));
    assert_eq!(lit_from(&flight, 0), [false, false, true, false, false]);
    assert_eq!(detent(&flight, TEST_BUTTON), 0);

    let back_s = flight.rewind_by_seconds(1.5).unwrap();
    assert_eq!(detent(&flight, TEST_BUTTON), 1, "it is still held");
    fly(&mut flight, back_s, 0.25);
    assert_eq!((seen(&flight), kept(&flight)), live);
}
