use sim_core::{TICKS_PER_SECOND, TickSpan};

use super::*;

static PIXELS: [u8; 8] = [9; 8];

fn place(name: &str) -> ScreenPlace {
    ScreenPlace {
        name: name.to_owned(),
        size_px: [2, 1],
        in_view: false,
        in_view_ahead: false,
    }
}

fn after(tenths: u64) -> SimInstant {
    SimInstant::START.advanced(TickSpan::from_ticks(TICKS_PER_SECOND / 10 * tenths))
}

fn picture(size_px: [u32; 2], drawing: u64) -> ScreenPicture<'static> {
    ScreenPicture::Srgb {
        size_px,
        rgba: &PIXELS,
        drawing,
    }
}

fn screen(
    name: &'static str,
    steps: u64,
    picture: ScreenPicture<'static>,
) -> CockpitScreen<'static> {
    CockpitScreen {
        name,
        primary: true,
        steps,
        picture,
    }
}

fn handed(unit: u32, steps: u64, picture: ScreenPicture<'static>) -> HandedScreens<'static> {
    HandedScreens {
        unit,
        screens: vec![screen("pfd", steps, picture)],
    }
}

/// What the only screen turns to: nothing new, dark or a picture in memory.
fn turn(
    deck: &mut CockpitScreens,
    place: &ScreenPlace,
    handed: &HandedScreens<'static>,
    now: SimInstant,
) -> Option<Drawn<'static>> {
    let mut changes = deck.turn(std::slice::from_ref(place), handed, now);
    assert!(changes.len() < 2);
    changes.pop().map(|change| change.drawn)
}

const LIT: Option<Drawn<'_>> = Some(Drawn::Pixels(&PIXELS));
const DARK: Option<Drawn<'_>> = Some(Drawn::Black);

#[test]
fn a_picture_is_drawn_once_for_each_drawing() {
    let mut deck = CockpitScreens::default();
    let mut turn = |unit, steps, drawing| {
        let handed = handed(unit, steps, picture([2, 1], drawing));
        turn(&mut deck, &place("pfd"), &handed, after(steps))
    };
    assert_eq!(turn(1, 1, 7), LIT);
    assert_eq!(turn(1, 2, 7), None, "the same drawing");
    assert_eq!(turn(1, 3, 8), LIT);
    assert_eq!(turn(2, 4, 8), LIT, "another set counts its own drawings");
}

#[test]
fn screens_that_change_together_are_drawn_in_turn() {
    let mut deck = CockpitScreens::default();
    let names = ["left", "middle", "right"];
    let places = names.map(place);
    let mut turn = |step| {
        let screens = names.map(|name| screen(name, step, picture([2, 1], step)));
        let handed = HandedScreens {
            unit: 1,
            screens: screens.into(),
        };
        let changes = deck.turn(&places, &handed, after(step));
        changes.iter().map(|change| change.nth).collect::<Vec<_>>()
    };
    assert_eq!(turn(1), [0, 1, 2], "all come on at once");
    let drawn: Vec<_> = (2..8).map(&mut turn).collect();
    assert_eq!(drawn, [[0], [1], [2], [0], [1], [2]]);
}

#[test]
fn screens_that_come_back_into_sight_are_all_drawn_first() {
    let mut deck = CockpitScreens::default();
    let names = ["left", "middle", "right"];
    let places = names.map(place);
    let mut turn = |step, drawings: [u64; 3], lost| {
        if lost {
            deck.lose_sight();
        }
        let screens = names.iter().zip(drawings);
        let screens = screens.map(|(name, nth)| screen(name, step, picture([2, 1], nth)));
        let handed = HandedScreens {
            unit: 1,
            screens: screens.collect(),
        };
        let changes = deck.turn(&places, &handed, after(step));
        changes.iter().map(|change| change.nth).collect::<Vec<_>>()
    };
    assert_eq!(turn(1, [1, 1, 1], false), [0, 1, 2]);
    // A minute later two have gone on, and none may show what it had.
    assert_eq!(turn(600, [9, 1, 9], true), [0, 2]);
    assert_eq!(turn(601, [10, 1, 10], false), [0], "in turn again");
}

#[test]
fn the_screens_are_in_sight_of_a_seat_and_from_outside() {
    use OperatorViewportMode::{ChartMap, Chase, Cockpit, HudForward, SensorAperture};
    use SlotCameraRole::{BellyNadir, CockpitInterior, External, LeftCabinWindow};
    let forward = SlotCameraRole::HudForward;
    for (mode, window, other, seen) in [
        (Cockpit, CockpitInterior, BellyNadir, true),
        (Cockpit, SlotCameraRole::PilotEye, BellyNadir, true),
        (Chase, External, BellyNadir, true),
        (Cockpit, forward, BellyNadir, false),
        (HudForward, forward, LeftCabinWindow, false),
        (HudForward, forward, External, true),
        (ChartMap, External, BellyNadir, false),
        (SensorAperture, External, BellyNadir, false),
        (SensorAperture, External, External, true),
    ] {
        assert_eq!(
            in_sight(mode, window, other),
            seen,
            "{mode:?} {window:?} {other:?}"
        );
    }
}

#[test]
fn a_screen_whose_avionics_stop_goes_dark_and_comes_back_with_them() {
    let mut deck = CockpitScreens::default();
    let mut turn = |steps, at| {
        let handed = handed(1, steps, picture([2, 1], 7));
        let change = turn(&mut deck, &place("pfd"), &handed, after(at));
        (change, deck.lit("pfd"))
    };
    assert_eq!(turn(5, 0), (LIT, true));
    assert_eq!(turn(5, 0), (None, true), "a paused flight");
    assert_eq!(turn(5, 10), (None, true));
    assert_eq!(turn(5, 11), (DARK, false));
    assert_eq!(turn(5, 12), (None, false));
    assert_eq!(turn(6, 13), (LIT, true));
    // A flight taken back finds them with fewer steps.
    assert_eq!(turn(2, 3), (None, true));
}

#[test]
fn a_screen_without_a_picture_that_fits_is_dark() {
    let mut deck = CockpitScreens::default();
    let nothing = HandedScreens::default();
    let pfd = place("pfd");
    assert_eq!(turn(&mut deck, &pfd, &nothing, after(0)), None);
    let lit = handed(1, 1, picture([2, 1], 1));
    let others = [
        nothing,
        handed(1, 9, ScreenPicture::Dark),
        handed(1, 9, picture([1, 2], 2)),
        handed(1, 9, picture([2, 2], 2)),
    ];
    for (case, other) in others.iter().enumerate() {
        assert_eq!(turn(&mut deck, &pfd, &lit, after(0)), LIT);
        assert_eq!(turn(&mut deck, &pfd, other, after(0)), DARK, "case {case}");
        assert_eq!(turn(&mut deck, &pfd, other, after(0)), None);
    }
}

/// The scene keeps pictures by the name of the screen, whichever aircraft has it.
#[test]
fn a_screen_of_the_same_name_in_another_aircraft_does_not_keep_the_picture() {
    let mut deck = CockpitScreens::default();
    let lit = handed(1, 1, picture([2, 1], 1));
    let nothing = HandedScreens::default();
    let smaller = ScreenPlace {
        size_px: [1, 1],
        ..place("pfd")
    };
    assert_eq!(turn(&mut deck, &place("pfd"), &lit, after(0)), LIT);
    for place in [&smaller, &place("pfd")] {
        let change = turn(&mut deck, place, &nothing, after(0));
        assert_eq!(change, DARK, "at its own size");
    }
}
