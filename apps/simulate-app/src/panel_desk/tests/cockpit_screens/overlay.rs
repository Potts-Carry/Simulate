//! A panel over the window that is the same instrument as the screens of the flight deck.

use super::*;

/// Whether the panel lies over the window in place of the dock.
fn covered(bench: &Bench) -> bool {
    bench.screen.as_ref().unwrap().rig.dock_covered()
}

/// Whether the panel was told that the crew has the screen `name` in view.
fn in_view(deck: &RefCell<Deck>, name: &str) -> bool {
    let deck = deck.borrow();
    let place = deck.places.iter().find(|place| place.name == name);
    place.unwrap().in_view
}

fn see_from(bench: &mut Bench, mode: OperatorViewportMode) {
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.supervisor_mut().set_viewport_mode(mode);
}

#[test]
fn the_crew_has_a_screen_in_view_whatever_it_shows() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    // The frame that a head turns in is drawn with what was in view before.
    let mut looks = |down_deg| {
        look_down(&mut bench, down_deg);
        look_down(&mut bench, down_deg);
        ["pfd_left", "mfd_center", "pfd_right"].map(|name| in_view(&deck, name))
    };
    assert!(looks(25.0)[0]);
    deck.borrow_mut().dark = true;
    assert!(looks(25.0)[0], "a dark one too");
    deck.borrow_mut().empty = true;
    assert!(looks(25.0)[0], "one without any picture too");
    assert_eq!(looks(5.0), [false; 3], "cut off by the edge of the window");
    assert!(looks(25.0)[0]);

    see_from(&mut bench, OperatorViewportMode::Chase);
    draw(&mut bench, 2);
    let deck = deck.borrow();
    assert_eq!(deck.places.len(), 11);
    assert!(deck.places.iter().all(|place| !place.in_view));
}

#[test]
fn a_panel_gives_way_to_its_screens_and_the_dock_does_not_flash_up() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    let docked = quads(&bench);
    deck.borrow_mut().lies_over = true;
    draw(&mut bench, 1);
    let laid_over = quads(&bench);
    assert!(covered(&bench) && laid_over < docked);

    look_down(&mut bench, 25.0);
    look_down(&mut bench, 25.0);
    let neither = laid_over - 1;
    assert_eq!((covered(&bench), quads(&bench)), (false, neither));
    // The panel learns of a look away one frame later.
    draw(&mut bench, 1);
    assert_eq!((covered(&bench), quads(&bench)), (false, neither));
    draw(&mut bench, 1);
    assert_eq!((covered(&bench), quads(&bench)), (true, laid_over));

    look_down(&mut bench, 25.0);
    look_down(&mut bench, 25.0);
    assert!(!covered(&bench));
    see_from(&mut bench, OperatorViewportMode::Chase);
    draw(&mut bench, 2);
    assert!(covered(&bench), "nobody outside reads the flight deck");
}

/// A screen that nobody can fly by keeps the panel away, and not the dock.
#[test]
fn the_dock_stands_in_for_a_dark_screen_in_view() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    let docked = quads(&bench);
    deck.borrow_mut().lies_over = true;
    deck.borrow_mut().dark = true;
    for _ in 0..3 {
        look_down(&mut bench, 25.0);
    }
    assert_eq!((covered(&bench), quads(&bench)), (false, docked));
}

/// A look at the right door, from which nothing of N642SP's main display is in the window.
const ASIDE_DEG: [f64; 2] = [70.0, 15.0];
/// A window too narrow for that display, unless the pilot looks right at it.
const NARROW: [u32; 2] = [600, 1080];

/// N642SP with avionics on its screens. Their panel is the same instrument, if it `lies_over`
/// the window at all.
fn skyhawk(lies_over: bool) -> Option<(Bench, Rc<RefCell<Deck>>)> {
    let (mut bench, deck) = seated_in("c172s", Equipment::default())?;
    deck.borrow_mut().lies_over = lies_over;
    draw(&mut bench, 2);
    Some((bench, deck))
}

/// Draws one frame in a window of `size_px` with the head `right_deg` and `down_deg` off.
fn glance(bench: &mut Bench, size_px: [u32; 2], [right_deg, down_deg]: [f64; 2]) {
    let mut look = head_down(down_deg);
    look.nudge(right_deg.to_radians(), 0.0);
    look_through(bench, size_px, look);
}

/// What the panel was told of the main display: in view, and in view straight ahead.
fn told(deck: &RefCell<Deck>) -> [bool; 2] {
    let deck = deck.borrow();
    let place = deck
        .places
        .iter()
        .find(|place| place.name == "main_display");
    let place = place.unwrap();
    [place.in_view, place.in_view_ahead]
}

#[test]
fn the_dock_stays_away_while_the_pilot_glances_aside_from_a_lit_screen() {
    let Some((mut bench, deck)) = skyhawk(false) else {
        return;
    };
    deck.borrow_mut().dark = true;
    draw(&mut bench, 2);
    let docked = quads(&bench);
    deck.borrow_mut().dark = false;
    draw(&mut bench, 2);
    let clear = quads(&bench);
    assert!(clear < docked, "the pilot reads the flight deck");

    for look in [ASIDE_DEG, ASIDE_DEG, ASIDE_DEG, [0.0; 2], [0.0; 2]] {
        glance(&mut bench, WINDOW, look);
        assert_eq!(quads(&bench), clear, "{look:?}");
    }

    // No screen to fly by is waiting straight ahead.
    deck.borrow_mut().dark = true;
    glance(&mut bench, WINDOW, ASIDE_DEG);
    glance(&mut bench, WINDOW, ASIDE_DEG);
    assert_eq!(quads(&bench), docked);
}

#[test]
fn a_panel_stays_away_while_the_pilot_glances_aside_and_comes_outside() {
    let Some((mut bench, deck)) = skyhawk(true) else {
        return;
    };
    see_from(&mut bench, OperatorViewportMode::Chase);
    draw(&mut bench, 2);
    let outside = quads(&bench);
    assert!(covered(&bench));
    assert_eq!(told(&deck), [false; 2]);

    see_from(&mut bench, OperatorViewportMode::Cockpit);
    draw(&mut bench, 2);
    let clear = quads(&bench);
    assert_eq!((covered(&bench), told(&deck)), (false, [true; 2]));
    for look in [ASIDE_DEG, ASIDE_DEG, ASIDE_DEG, [0.0; 2], [0.0; 2]] {
        glance(&mut bench, WINDOW, look);
        assert_eq!((covered(&bench), quads(&bench)), (false, clear), "{look:?}");
    }
    glance(&mut bench, WINDOW, ASIDE_DEG);
    glance(&mut bench, WINDOW, ASIDE_DEG);
    assert_eq!(told(&deck), [false, true]);

    // The panel learns of the view from outside one frame later, and no dock fills that in.
    see_from(&mut bench, OperatorViewportMode::Chase);
    draw(&mut bench, 1);
    assert_eq!((covered(&bench), quads(&bench)), (false, outside - 1));
    draw(&mut bench, 1);
    assert_eq!((covered(&bench), quads(&bench)), (true, outside));
}

#[test]
fn a_panel_lies_over_a_window_too_narrow_for_its_screen_until_the_pilot_looks_at_it() {
    let Some((mut bench, deck)) = skyhawk(true) else {
        return;
    };
    let mut looks = |look| {
        glance(&mut bench, NARROW, look);
        glance(&mut bench, NARROW, look);
        (covered(&bench), told(&deck))
    };
    let at_the_display = [2.5, 13.0];
    assert_eq!(looks([0.0; 2]), (true, [false; 2]));
    assert_eq!(looks(at_the_display), (false, [true, false]));
    assert_eq!(looks(ASIDE_DEG), (true, [false; 2]));
}
