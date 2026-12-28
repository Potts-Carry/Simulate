//! Keys of the keyboard on those of the avionics, in flight.

use std::rc::Rc;

use sim_avionics_bay::{PanelControl, PanelUse};
use sim_scenario::SimTimeScale;

use super::*;
use crate::tests::two_axis::{STEP_HZ, TwoAxis, TwoAxisMaker};

fn flight(units: &[&str]) -> Flight {
    let softkey = |unit: &str, number| {
        let name = format!("softkey_{number}");
        PanelControl::key(unit, &name, &name).used_as(PanelUse::Softkey(number))
    };
    let controls = units
        .iter()
        .flat_map(|unit| [softkey(unit, 1), softkey(unit, 2)])
        .chain([PanelControl::key("audio", "menu", "MENU")]);
    let maker = TwoAxisMaker::for_livery("n642sp").with_controls(controls.collect());
    let mut flight = Flight::new().unwrap();
    flight.equip(vec![Rc::new(maker)]).unwrap();
    flight.select_livery("c172s", "n642sp").unwrap();
    flight.restart().unwrap();
    flight
}

/// The avionics are asked first, so a key they share with the aircraft's own panel would
/// never reach that panel.
#[test]
fn no_shifted_key_of_the_aircrafts_panel_works_the_avionics_as_well() {
    let shared: Vec<_> = crate::keyboard::auxiliary::KEYS
        .into_iter()
        .filter_map(|(code, work)| Some((code, work, worked_by(code)?)))
        .collect();
    assert!(shared.is_empty(), "{shared:?}");
}

/// What the avionics read of their softkeys after another step.
fn read(flight: &mut Flight) -> Vec<bool> {
    let step_s = 1.0 / STEP_HZ as f64;
    let ran = flight.advance_by(step_s, Default::default(), SimTimeScale::RealTime);
    ran.unwrap();
    let set = TwoAxis::of(flight.avionics().unwrap());
    let told = set.state.controls.last().unwrap();
    let softkeys = told.len() - 1;
    told.iter()
        .take(softkeys)
        .map(|value| *value == Some(1.0))
        .collect()
}

const DOWN: Stroke = Stroke {
    code: KeyCode::F2,
    pressed: true,
    repeat: false,
    shift: true,
};
const UP: Stroke = Stroke {
    pressed: false,
    ..DOWN
};
const REPEAT: Stroke = Stroke {
    repeat: true,
    ..DOWN
};

#[test]
fn a_softkey_is_in_for_as_long_as_its_key_is_down() {
    let mut flight = flight(&["left"]);
    let mut keys = AvionicsKeys::default();
    assert!(keys.stroke(&mut flight, DOWN, None));
    assert_eq!(read(&mut flight), [false, true]);
    // Shift is let go first, and the keyboard repeats the key meanwhile.
    let late = Stroke {
        shift: false,
        ..REPEAT
    };
    assert!(keys.stroke(&mut flight, late, None));
    assert_eq!(read(&mut flight), [false, true]);
    let up = Stroke { shift: false, ..UP };
    assert!(keys.stroke(&mut flight, up, None));
    assert_eq!(read(&mut flight), [false, false]);
    assert!(!keys.stroke(&mut flight, up, None), "it holds nothing now");
}

#[test]
fn it_is_that_of_the_display_pointed_at_or_of_the_first() {
    for (pointed, in_) in [
        (None, [false, true, false, false]),
        (Some("right"), [false, false, false, true]),
        // The audio panel has keys and no softkeys.
        (Some("audio"), [false, true, false, false]),
    ] {
        let mut flight = flight(&["left", "right"]);
        let mut keys = AvionicsKeys::default();
        assert!(keys.stroke(&mut flight, DOWN, pointed));
        assert_eq!(read(&mut flight), in_, "{pointed:?}");
    }
}

/// Without Shift, or without a softkey, the key goes on to what the simulator does with it.
#[test]
fn the_simulator_keeps_its_own_function_keys() {
    let mut flight = flight(&["left"]);
    let mut keys = AvionicsKeys::default();
    let plain = Stroke {
        shift: false,
        ..DOWN
    };
    assert!(!keys.stroke(&mut flight, plain, None));
    let none = Stroke {
        code: KeyCode::F7,
        ..DOWN
    };
    assert!(!keys.stroke(&mut flight, none, None));
    assert_eq!(read(&mut flight), [false, false]);
    let mut bare = Flight::new().unwrap();
    assert!(!keys.stroke(&mut bare, DOWN, None));
}

/// The window lost the focus and its keyboard with it: the key came up unseen.
#[test]
fn a_softkey_whose_key_came_up_unseen_is_let_go() {
    let mut flight = flight(&["left"]);
    let mut keys = AvionicsKeys::default();
    keys.stroke(&mut flight, DOWN, None);
    assert_eq!(read(&mut flight), [false, true]);
    flight.take_hands_off();
    assert_eq!(read(&mut flight), [false, false]);
    let plain = Stroke {
        shift: false,
        ..DOWN
    };
    assert!(
        !keys.stroke(&mut flight, plain, None),
        "the simulator's again"
    );
}

/// The keys and the knob of a mode controller and of two displays.
fn with_modes() -> Flight {
    let controls = vec![
        PanelControl::key("left", "menu", "MENU").used_as(PanelUse::Menu),
        PanelControl::key("right", "menu", "MENU").used_as(PanelUse::Menu),
        PanelControl::key("modes", "level", "LVL").used_as(PanelUse::Level),
        PanelControl::knob("modes", "altitude", "ALT").used_as(PanelUse::Altitude),
    ];
    let maker = TwoAxisMaker::for_livery("n642sp").with_controls(controls);
    let mut flight = Flight::new().unwrap();
    flight.equip(vec![Rc::new(maker)]).unwrap();
    flight.select_livery("c172s", "n642sp").unwrap();
    flight.restart().unwrap();
    flight
}

/// What they read of all their controls after another step.
fn told(flight: &mut Flight) -> Vec<Option<f64>> {
    let step_s = 1.0 / STEP_HZ as f64;
    let ran = flight.advance_by(step_s, Default::default(), SimTimeScale::RealTime);
    ran.unwrap();
    let set = TwoAxis::of(flight.avionics().unwrap());
    set.state.controls.last().unwrap().clone()
}

fn down(code: KeyCode) -> Stroke {
    Stroke { code, ..DOWN }
}

#[test]
fn a_letter_with_shift_holds_the_key_it_stands_for() {
    let mut flight = with_modes();
    let mut keys = AvionicsKeys::default();
    let level = down(KeyCode::KeyL);
    assert!(keys.stroke(&mut flight, level, None));
    assert_eq!(told(&mut flight).get(2), Some(&Some(1.0)));
    let up = Stroke {
        pressed: false,
        ..level
    };
    assert!(keys.stroke(&mut flight, up, None));
    assert_eq!(told(&mut flight).get(2), Some(&Some(0.0)));
    let plain = Stroke {
        shift: false,
        ..level
    };
    assert!(!keys.stroke(&mut flight, plain, None));
    let absent = down(KeyCode::KeyH);
    assert!(
        !keys.stroke(&mut flight, absent, None),
        "it has no such key"
    );
}

#[test]
fn a_key_of_a_display_is_that_of_the_one_pointed_at_if_it_has_it() {
    for (pointed, in_) in [
        (None, [Some(1.0), Some(0.0)]),
        (Some("right"), [Some(0.0), Some(1.0)]),
        (Some("modes"), [Some(1.0), Some(0.0)]),
    ] {
        let mut flight = with_modes();
        let mut keys = AvionicsKeys::default();
        assert!(keys.stroke(&mut flight, down(KeyCode::KeyM), pointed));
        assert_eq!(told(&mut flight).get(..2), Some(&in_[..]), "{pointed:?}");
    }
}

#[test]
fn the_altitude_knob_turns_with_every_repeat() {
    let mut flight = with_modes();
    let mut keys = AvionicsKeys::default();
    let before = told(&mut flight).last().copied().flatten().unwrap();
    let up = down(KeyCode::PageUp);
    let again = Stroke { repeat: true, ..up };
    for stroke in [up, again, again, down(KeyCode::PageDown)] {
        assert!(keys.stroke(&mut flight, stroke, None));
    }
    assert_eq!(told(&mut flight).last(), Some(&Some(before + 2.0)));
}
