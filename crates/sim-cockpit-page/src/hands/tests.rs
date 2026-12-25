use sim_aircraft_systems::ControlKind;

use super::*;
use crate::made_up::{control, detents, guarded, range};

const NOWHERE: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 10.0,
    h: 30.0,
};

fn standing(at: Place) -> Standing {
    Standing {
        at,
        guard_open: false,
    }
}

fn trim() -> Control {
    let travel = range(-5.0, 5.0, "deg", &[("TAKEOFF", 1.0, 0.5)]);
    control("trim", "Pitch trim", ControlKind::Wheel, travel)
}

fn asked(control: &Control, at: Place, act: Act, finger: [f32; 2]) -> Asked {
    put_down(control, standing(at), (act, NOWHERE), finger)
}

fn hold(act: Act, start: f64) -> Hold {
    Hold {
        control: ControlId {
            panel: 0,
            control: 0,
        },
        act,
        zone: NOWHERE,
        face: NOWHERE,
        from: [5.0, 15.0],
        start,
        used: false,
    }
}

#[test]
fn a_far_place_is_reached_one_place_after_the_other() {
    use ControlWork::ToDetent;
    let switch = control(
        "s",
        "S",
        ControlKind::Toggle,
        detents(&["A", "B", "C", "D"], 0),
    );
    let go = |from, to| asked(&switch, Place::Detent(from), Act::Go(to), [0.0; 2]);
    assert_eq!(
        go(0, 3),
        Asked::Works(vec![ToDetent(1), ToDetent(2), ToDetent(3)])
    );
    assert_eq!(go(3, 1), Asked::Works(vec![ToDetent(2), ToDetent(1)]));
    assert_eq!(go(2, 2), Asked::Works(Vec::new()));
}

#[test]
fn a_lever_with_notches_goes_to_the_one_under_the_finger() {
    use ControlWork::ToDetent;
    // Three notches in 30 mm: the finger at 25 mm is at the third.
    let flaps = control(
        "f",
        "F",
        ControlKind::Lever,
        detents(&["UP", "15", "35"], 0),
    );
    let follow = |now, y| asked(&flaps, Place::Detent(now), Act::Follow, [5.0, y]);
    assert_eq!(
        follow(0, 25.0),
        Asked::Works(vec![ToDetent(1), ToDetent(2)])
    );
    assert_eq!(follow(0, 9.0), Asked::Works(Vec::new()));
    // Beyond its ends the lever stays at the last notch.
    let moved = hold(Act::Follow, 0.0).moved(&flaps, standing(Place::Detent(1)), [5.0, 33.0]);
    assert_eq!(moved, [ToDetent(2)]);
}

#[test]
fn a_touch_beside_a_knob_turns_it_a_twentieth_and_stops_at_a_mark() {
    let step = |now, up| asked(&trim(), Place::At(now), Act::Step { up }, [0.0; 2]);
    let to = |value| Asked::Works(vec![ControlWork::To(value)]);
    // A twentieth of ten degrees is half of one.
    assert_eq!(step(-3.0, true), to(-2.5));
    assert_eq!(step(-3.0, false), to(-3.5));
    assert_eq!(step(0.75, true), to(1.0));
    assert_eq!(step(1.25, false), to(1.0));
    // It does not stay at the mark.
    assert_eq!(step(1.0, true), to(1.5));
    assert_eq!(step(4.75, true), to(5.0));
    assert_eq!(step(5.0, true), Asked::End);
}

#[test]
fn a_wheel_is_rolled_from_where_it_stood_and_caught_at_its_mark() {
    let (trim, hold) = (trim(), hold(Act::Roll, -3.0));
    // 60 mm are the whole ten degrees: 6 mm up are one.
    let rolled = |y| hold.moved(&trim, standing(Place::At(-3.0)), [5.0, y]);
    let close = |works: Vec<ControlWork>, wanted: f64| match works.as_slice() {
        [ControlWork::To(value)] => assert!((value - wanted).abs() < 1e-5, "{value}"),
        other => panic!("{other:?}"),
    };
    close(rolled(9.0), -2.0);
    close(rolled(21.0), -4.0);
    close(rolled(-100.0), 5.0);
    // 23.5 mm up would be 0.917; the mark at 1.0 is within 0.15 of it, and catches.
    assert_eq!(rolled(-8.5), [ControlWork::To(1.0)]);
    assert_eq!(rolled(15.0), []);
}

#[test]
fn a_knob_without_ends_is_turned_by_steps_from_where_it_was_taken() {
    let tuning = control("t", "Tuning", ControlKind::Knob, Travel::Endless);
    let step = |up| asked(&tuning, Place::Turned(400), Act::Step { up }, [0.0; 2]);
    let turn = |steps| Asked::Works(vec![ControlWork::Turn(steps)]);
    assert_eq!((step(true), step(false)), (turn(1), turn(-1)));

    // Taken at 400 and turned to 402 since: 3 mm to the right or up are a step.
    let hold = hold(Act::Turn, 400.0);
    let moved = |x, y| hold.moved(&tuning, standing(Place::Turned(402)), [x, y]);
    assert_eq!(moved(20.0, 15.0), [ControlWork::Turn(3)]);
    assert_eq!(moved(5.0, 18.0), [ControlWork::Turn(-3)]);
    assert_eq!(moved(11.0, 15.0), []);
    assert_eq!(report(&tuning, standing(Place::Turned(402))), "TUNING");
}

#[test]
fn a_push_goes_to_the_place_that_springs_back_or_else_to_the_next() {
    use ControlWork::ToDetent;
    let button = |names: &[&str]| control("b", "B", ControlKind::Button, detents(names, 0));
    let push = |button: &Control, now| asked(button, Place::Detent(now), Act::Press, [0.0; 2]);
    let held = button(&["RELEASED", "*PRESSED"]);
    assert_eq!(push(&held, 0), Asked::Works(vec![ToDetent(1)]));
    assert_eq!(push(&held, 1), Asked::Works(vec![ToDetent(1)]));
    let latched = button(&["OFF", "LOW", "HIGH"]);
    assert_eq!(push(&latched, 1), Asked::Works(vec![ToDetent(2)]));
    assert_eq!(push(&latched, 2), Asked::Works(vec![ToDetent(0)]));
}

#[test]
fn a_finger_has_slid_off_a_little_beyond_the_edge() {
    let push = hold(Act::Press, 0.0);
    assert!(!push.has_slid_off([11.4, 15.0]));
    assert!(push.has_slid_off([11.6, 15.0]));
    assert!(!hold(Act::Follow, 0.0).has_slid_off([15.9, 15.0]));
    assert!(hold(Act::Follow, 0.0).has_slid_off([16.1, 15.0]));
    assert!(!hold(Act::Turn, 0.0).has_slid_off([300.0, 15.0]));
}

#[test]
fn a_refusal_names_the_control_and_what_to_do_first() {
    let shut = |kind| {
        let switch = control(
            "dump",
            "Cabin dump",
            ControlKind::Toggle,
            detents(&["A", "B"], 0),
        );
        refusal(&guarded(switch, kind, Keeps::Every), Refused::GuardShut)
    };
    assert_eq!(
        shut(GuardKind::Cover),
        "CABIN DUMP NOT MOVED - ITS COVER IS SHUT. OPEN IT FIRST."
    );
    assert_eq!(
        shut(GuardKind::Wire),
        "CABIN DUMP NOT MOVED - IT IS WIRED. BREAK THE WIRE FIRST."
    );
}

#[test]
fn a_report_says_where_the_control_stands() {
    let battery = control(
        "b",
        "Battery",
        ControlKind::Toggle,
        detents(&["OFF", "ON"], 0),
    );
    assert_eq!(report(&battery, standing(Place::Detent(1))), "BATTERY - ON");
    assert_eq!(
        report(&trim(), standing(Place::At(1.25))),
        "PITCH TRIM - 1.2 deg"
    );
}

#[test]
fn only_what_has_a_spring_is_let_go_of() {
    let switch = |names| control("s", "S", ControlKind::Toggle, detents(names, 0));
    assert!(!has_a_spring(&switch(&["OFF", "ON"])));
    assert!(has_a_spring(&switch(&["OFF", "*ON"])));
    let covered = guarded(switch(&["OFF", "ON"]), GuardKind::Cover, Keeps::Every);
    assert!(!has_a_spring(&covered));
    let pulled = guarded(switch(&["OFF", "ON"]), GuardKind::Pull, Keeps::Every);
    assert!(has_a_spring(&pulled));
}
