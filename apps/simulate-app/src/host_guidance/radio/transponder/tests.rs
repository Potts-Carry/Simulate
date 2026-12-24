use sim_core::analog::{Panel, TransponderHead, TransponderMode};

use super::super::Stack;
use super::super::tests::{at, turned};
use super::*;

/// Newark, 1,000 m up and 20 km north-west of the radar there.
fn near_newark() -> Ether<'static> {
    at(40.82, -74.34, 1_000.0)
}

fn head(stack: &mut Stack, ether: Ether<'_>) -> TransponderHead {
    let mut panel = Panel::default();
    stack.read(&mut panel, ether, None).unwrap();
    panel.transponder
}

/// A stack whose tuning controls address the transponder.
fn addressed() -> Stack {
    let mut stack = Stack::default();
    for _ in 0..3 {
        stack.command(Command::Select);
    }
    stack
}

#[test]
fn the_controls_reach_the_transponder_after_the_direction_finder() {
    let mut stack = addressed();
    let shown = head(&mut stack, near_newark());
    assert!(shown.selected);
    assert_eq!(shown.mode, TransponderMode::Altitude);
    assert_eq!(shown.code, [1, 2, 0, 0]);
    assert_eq!(shown.flight_level, Some(33));
    stack.command(Command::Select);
    assert!(!head(&mut stack, near_newark()).selected);
}

#[test]
fn each_tuning_control_has_a_digit_of_the_code() {
    let mut stack = addressed();
    for command in [
        Command::Tune(COARSE_STEPS),
        Command::Tune(-1),
        Command::Course(COARSE_COURSE),
        Command::Course(-1),
    ] {
        stack.command(command);
    }
    assert_eq!(head(&mut stack, near_newark()).code, [2, 1, 1, 7]);
    stack.command(Command::Vor);
    assert_eq!(head(&mut stack, near_newark()).code, [1, 2, 0, 0]);
}

#[test]
fn only_the_altitude_position_reports_the_altitude() {
    let mut stack = addressed();
    let mut seen = Vec::new();
    for _ in 0..4 {
        stack.command(Command::Loc);
        let shown = head(&mut stack, near_newark());
        seen.push((shown.mode, shown.flight_level.is_some()));
    }
    let expected = [
        (TransponderMode::Off, false),
        (TransponderMode::Standby, false),
        (TransponderMode::On, false),
        (TransponderMode::Altitude, true),
    ];
    assert_eq!(seen, expected);
}

#[test]
fn the_lamp_and_the_ident_button_work_through_the_stack() {
    let mut stack = addressed();
    let mut lit = 0;
    for frame in 0..200 {
        let ether = turned(near_newark(), f64::from(frame) * 0.05, 0.0);
        lit += usize::from(head(&mut stack, ether).replying);
    }
    assert!(lit > 10, "radars about New York light it, {lit} of 200");
    stack.command(Command::Direct);
    let pressed = turned(near_newark(), 10.0, 0.0);
    assert!(head(&mut stack, pressed).identifying);
    let later = turned(near_newark(), 29.0, 0.0);
    assert!(!head(&mut stack, later).identifying);
}
