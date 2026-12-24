use super::*;
use crate::stage::{Land, after, beside, radar, scene};

/// Kwajalein, whose next radar stands across half an ocean.
const LONELY: [u8; 4] = *b"KWA\0";

/// Instants of the first minute at which the lamp is lit, sampled 30 times a second.
fn lit(set: &mut Transponder, place: &Geodetic, land: &Land) -> usize {
    let mut lit = 0;
    for frame in 0..1_800_u64 {
        let at = after(frame * 1_000 / 30);
        set.listen(at, place, 0.0, scene(land)).unwrap();
        lit += usize::from(set.replying(at));
    }
    lit
}

#[test]
fn the_lamp_lights_as_the_beam_goes_by() {
    let foot = radar(LONELY).foot;
    let place = beside(&foot, [0.0, 40_000.0], 2_500.0);
    let lit = lit(&mut Transponder::default(), &place, &Land(None));
    // 12.5 turns in a minute, 0.4 s of light each: 150 frames, less the first turn.
    assert!((130..=160).contains(&lit), "{lit} frames");
}

#[test]
fn a_hill_and_the_horizon_hide_the_aircraft_from_the_radar() {
    let foot = radar(LONELY).foot;
    let behind = beside(&foot, [0.0, 40_000.0], 300.0);
    let ridge = Land(Some((foot, [18_000.0, 22_000.0], 1_500.0)));
    assert_eq!(lit(&mut Transponder::default(), &behind, &ridge), 0);
    let far = beside(&foot, [0.0, 140_000.0], 300.0);
    assert_eq!(lit(&mut Transponder::default(), &far, &Land(None)), 0);
}

#[test]
fn a_set_on_standby_answers_nobody() {
    let foot = radar(LONELY).foot;
    let place = beside(&foot, [0.0, 40_000.0], 2_500.0);
    for mode in [Mode::Off, Mode::Standby] {
        let mut set = Transponder {
            mode,
            ..Transponder::default()
        };
        set.identify(after(0));
        assert_eq!(lit(&mut set, &place, &Land(None)), 0);
        assert!(!set.identifying(after(1)));
    }
}

#[test]
fn the_identification_pulse_lasts_eighteen_seconds() {
    let mut set = Transponder::default();
    assert!(!set.identifying(after(0)));
    set.identify(after(5_000));
    assert!(set.identifying(after(22_900)));
    assert!(!set.identifying(after(23_100)));
    // A flight taken back to before the press has not been pointed out yet.
    assert!(!set.identifying(after(4_000)));
}

#[test]
fn each_knob_turns_its_own_digit_round_from_seven_to_nought() {
    let mut set = Transponder::default();
    assert_eq!(set.code(), [1, 2, 0, 0]);
    set.turn(0, 6);
    set.turn(1, -1);
    set.turn(2, -1);
    set.turn(3, 9);
    set.turn(4, 1);
    assert_eq!(set.code(), [7, 1, 7, 1]);
    set.select_visual();
    assert_eq!(set.code(), [1, 2, 0, 0]);
}

#[test]
fn the_switch_goes_round_its_four_positions() {
    let mut mode = Mode::Off;
    for next in [Mode::Standby, Mode::On, Mode::Altitude, Mode::Off] {
        mode = mode.next();
        assert_eq!(mode, next);
    }
}
