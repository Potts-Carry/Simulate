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
