//! Flights with systems that are taken back and flown again.

use sim_input::{InputMapper, ProfileLibrary};

use super::*;
use crate::keyboard::Keyboard;
use crate::tests::one_bus::steady::{Kept, Steady, SteadyMaker, fifty_hz};

#[test]
fn a_flight_with_systems_repeats_after_a_rewind() {
    let package = Package::new("repeat");
    let mut flight = package.airborne(OneBusMaker::of(&package.id));
    fly(&mut flight, 1.0, 0.25);
    work(&mut flight, FLAPS, ControlWork::ToDetent(1));
    fly(&mut flight, 5.0, 0.25);
    let live = seen(&flight);
    assert_eq!(detent(&flight, FLAP_BREAKER), 0, "it tripped on the way");

    let back_s = flight.rewind_by_seconds(4.0).unwrap();
    assert_eq!(detent(&flight, FLAP_BREAKER), 1);
    assert_eq!(flight.signal(FLAP_MOTOR), Some(1.0));
    assert_ne!(seen(&flight), live);
    fly(&mut flight, back_s, 0.25);
    assert_eq!(seen(&flight), live, "the same flight, bit for bit");
}

/// Flies the aircraft with systems that step every `systems` beside avionics that step
/// every `avionics` and ask of the aircraft now and then, in frames that end between two
/// steps of the flight model, takes the flight back four seconds and flies it again.
/// Returns what the avionics kept.
fn repeats_beside_avionics(test: &str, systems: TickSpan, avionics: TickSpan) -> Kept {
    const FRAME_S: f64 = 0.26;
    let package = Package::new(test);
    let maker = OneBusMaker::of(&package.id).stepping_every(systems);
    let mut flight = package.simulator(maker);
    let avionics = SteadyMaker::every(&package.id, avionics).asking(1.0);
    flight.equip(vec![Rc::new(avionics)]).unwrap();
    package.fly_in(&mut flight).unwrap();
    let both = |flight: &Flight| {
        let set = flight.avionics().expect("the avionics fit the aircraft");
        (seen(flight), Steady::of(set).kept.clone())
    };
    fly(&mut flight, 4.0 * FRAME_S, FRAME_S);
    work(&mut flight, FLAPS, ControlWork::ToDetent(1));
    fly(&mut flight, 20.0 * FRAME_S, FRAME_S);
    let live = both(&flight);
    assert_eq!(detent(&flight, FLAP_BREAKER), 0, "it tripped on the way");

    let back_s = flight.rewind_by_seconds(4.0).unwrap();
    assert!(
        flight.master_now() > flight.now(),
        "the frame ended after the aircraft's last step"
    );
    assert_eq!(detent(&flight, FLAP_BREAKER), 1);
    fly(&mut flight, back_s, FRAME_S);
    assert_eq!(both(&flight), live, "the same flight, bit for bit");
    // What the avionics kept holds every signal they were told at every step.
    assert_eq!(live.1.named, SIGNALS.len());
    assert_eq!(live.1.read.first(), Some(&Some(BUS_V)));
    live.1
}

#[test]
fn systems_and_avionics_at_their_own_rates_repeat_between_two_steps_of_the_model() {
    // The flight model makes 120 steps a second, the avionics 50.
    let kept = repeats_beside_avionics("ahead", model_steps(1), fifty_hz());
    assert_eq!(kept.steps, 312, "6.24 s of flight");
}

#[test]
fn periods_that_divide_neither_each_other_nor_half_a_second_repeat() {
    // Seven steps of the flight model are 58.3 ms; the avionics step every 30 ms; a
    // checkpoint is taken every half second.
    let avionics = TickSpan::from_ticks(TICKS_PER_SECOND / 100 * 3);
    let kept = repeats_beside_avionics("uneven", model_steps(7), avionics);
    assert_eq!(kept.steps, 208, "6.24 s of flight");
}

#[test]
fn what_is_queued_for_later_waits_in_the_checkpoint() {
    let package = Package::new("queued");
    let mut flight = package.airborne(OneBusMaker::of(&package.id));
    fly(&mut flight, 1.0, 0.25);
    let in_tenths = |flight: &Flight, tenths: u64| {
        let span = TickSpan::from_ticks(TICKS_PER_SECOND / 10 * tenths);
        flight.now().advanced(span)
    };
    // The flaps go down in 0.7 s; the battery dies in 1.6 s and is mended in 3.3 s.
    let down = action(&flight, FLAPS, ControlWork::ToDetent(1));
    let (lowered, dies, mended) = (
        in_tenths(&flight, 7),
        in_tenths(&flight, 16),
        in_tenths(&flight, 33),
    );
    assert!(flight.work_at(lowered, down));
    let block = flight.plant_block_mut().unwrap();
    assert!(block.queue_systems_fault(dies, DEAD_BATTERY, true));
    assert!(block.queue_systems_fault(mended, DEAD_BATTERY, false));
    assert!(!block.queue_systems_fault(mended, "another", true));
    fly(&mut flight, 5.0, 0.25);
    let live = seen(&flight);
    let breaker = detent(&flight, FLAP_BREAKER);
    assert_eq!(breaker, 0, "the motor ran 0.9 s before and 0.6 s after");
    assert_eq!(flight.signal(BUS_VOLTS), Some(BUS_V));

    // Back to where the battery is dead and its mending waits.
    let back_s = flight.rewind_by_seconds(3.0).unwrap();
    assert_eq!(flight.signal(BUS_VOLTS), None);
    assert_eq!(held(&flight), [None]);
    assert_eq!(detent(&flight, FLAP_BREAKER), 1);
    fly(&mut flight, back_s, 0.25);
    assert_eq!(seen(&flight), live);

    // Back to before any of it, where the hand has not come to the flap lever yet.
    let back_s = flight.rewind_by_seconds(4.5).unwrap();
    assert_eq!(detent(&flight, FLAPS), 0);
    assert_eq!(flight.signal(BUS_VOLTS), Some(BUS_V));
    fly(&mut flight, back_s, 0.25);
    assert_eq!(seen(&flight), live);
}

#[test]
fn a_button_goes_back_with_the_flight_and_is_let_go_where_no_hand_holds_it() {
    let package = Package::new("held");
    let mut flight = package.airborne(OneBusMaker::of(&package.id));
    fly(&mut flight, 1.0, 0.25);
    work(&mut flight, TEST_BUTTON, ControlWork::ToDetent(1));
    fly(&mut flight, 5.0, 0.25);
    let live = seen(&flight);
    assert_eq!(flight.signal(TEST_LAMP), Some(1.0));

    // The hand is still on it: the flight repeats with the button down.
    let back_s = flight.rewind_by_seconds(4.0).unwrap();
    assert_eq!(detent(&flight, TEST_BUTTON), 1);
    fly(&mut flight, back_s, 0.25);
    assert_eq!(seen(&flight), live);
    assert_eq!(flight.signal(PRESSES), Some(1.0));

    // The hand goes, and the flight is taken back to when it was on.
    work(&mut flight, TEST_BUTTON, ControlWork::Release);
    fly(&mut flight, 1.0, 0.25);
    assert_eq!(detent(&flight, TEST_BUTTON), 0);
    flight.rewind_by_seconds(3.0).unwrap();
    assert_eq!(detent(&flight, TEST_BUTTON), 1, "as the flight was then");
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, TEST_BUTTON), 0, "no hand holds it now");
    assert_eq!(flight.signal(TEST_LAMP), Some(0.0));
    assert_eq!(flight.signal(PRESSES), Some(1.0));

    // Whatever takes the hands off the cockpit lets it go.
    work(&mut flight, TEST_BUTTON, ControlWork::ToDetent(1));
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, TEST_BUTTON), 1);
    flight.take_hands_off();
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, TEST_BUTTON), 0);
    work(&mut flight, TEST_BUTTON, ControlWork::ToDetent(1));
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, TEST_BUTTON), 1);
    let mut mapper = InputMapper::new(ProfileLibrary::default());
    Keyboard::default().release_all(&mut mapper, &mut flight);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(detent(&flight, TEST_BUTTON), 0);
    assert_eq!(flight.signal(PRESSES), Some(3.0));
}

#[test]
fn what_is_held_in_the_flight_model_goes_back_with_the_flight() {
    let package = Package::new("property");
    let mut flight = package.airborne(OneBusMaker::of(&package.id));
    fly(&mut flight, 1.0, 0.25);
    work(&mut flight, FLAPS, ControlWork::ToDetent(1));
    fly(&mut flight, 1.0, 0.25);
    assert_eq!(held(&flight), [Some(1.0)]);
    let out = flight.signal(FLAP_POSITION).unwrap();
    assert!((0.1..0.2).contains(&out), "a second of six: {out}");

    // The breaker trips, and the flight model has its own command again.
    fly(&mut flight, 1.5, 0.25);
    assert_eq!(held(&flight), [None]);
    let let_go = seen(&flight);
    let coming_in = flight.signal(FLAP_POSITION).unwrap();
    assert!(coming_in < 0.25, "{coming_in}");

    // Back to where it is held.
    let back_s = flight.rewind_by_seconds(1.5).unwrap();
    assert_eq!(held(&flight), [Some(1.0)]);
    assert_eq!(flight.signal(FLAP_POSITION), Some(out));
    fly(&mut flight, back_s, 0.25);
    assert_eq!(seen(&flight), let_go);

    // On, and back to where it is let go.
    fly(&mut flight, 1.0, 0.25);
    flight.rewind_by_seconds(1.0).unwrap();
    assert_eq!(seen(&flight), let_go);
    fly(&mut flight, 0.25, 0.25);
    assert_eq!(held(&flight), [None]);
    assert!(flight.signal(FLAP_POSITION).unwrap() < coming_in);
}
