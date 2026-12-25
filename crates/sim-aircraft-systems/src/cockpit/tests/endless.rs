//! A knob that turns without an end.

use super::*;

fn with_tuning(guard: Option<Guard>) -> (Cockpit, ControlId) {
    let mut cockpit = cockpit();
    let knob = control("tuning", ControlKind::Knob, Travel::Endless, guard);
    cockpit.panels[0].controls.push(knob);
    let at = id(&cockpit, "tuning");
    (cockpit, at)
}

#[test]
fn it_counts_the_steps_it_is_turned_with_their_direction() {
    let (cockpit, tuning) = with_tuning(None);
    assert_eq!(cockpit.check(), Ok(()));
    let mut positions = cockpit.at_rest();
    assert_eq!(positions.turned(tuning), Some(0));
    for (steps, stands) in [(1, 1), (3, 4), (-6, -2), (0, -2), (1_000, 998)] {
        cockpit
            .work(&mut positions, tuning, ControlWork::Turn(steps))
            .unwrap();
        assert_eq!(positions.turned(tuning), Some(stands));
    }
    // Letting it go leaves it where it is: nothing in it springs back.
    cockpit
        .work(&mut positions, tuning, ControlWork::Release)
        .unwrap();
    assert_eq!(positions.turned(tuning), Some(998));
    assert!(cockpit.held(&positions).is_empty());
    assert!(cockpit.fits(&positions));
    assert_eq!(positions.detent(tuning), None);
    assert_eq!(positions.value(tuning), None);
}

#[test]
fn it_has_no_places_and_nothing_else_turns_by_steps() {
    let (cockpit, tuning) = with_tuning(None);
    let mut positions = cockpit.at_rest();
    let before = positions.clone();
    let mut work = |id, work| cockpit.work(&mut positions, id, work);
    assert_eq!(
        work(tuning, ControlWork::ToDetent(0)),
        Err(Refused::NoSuchPlace)
    );
    assert_eq!(work(tuning, ControlWork::To(1.0)), Err(Refused::NotARange));
    for (name, refused) in [
        ("battery", Refused::NotEndless),
        ("knob", Refused::NotEndless),
        ("place", Refused::NothingMoves),
    ] {
        assert_eq!(
            work(id(&cockpit, name), ControlWork::Turn(1)),
            Err(refused),
            "{name}"
        );
    }
    assert_eq!(positions, before);
    assert_eq!(cockpit.stands_at(&positions, "tuning", "ON"), None);
}

#[test]
fn a_guard_keeps_it_from_every_turn_and_cannot_keep_a_line() {
    let cover = Guard {
        shuts_to_rest: false,
        ..COVER
    };
    let (cockpit, tuning) = with_tuning(Some(cover));
    assert_eq!(cockpit.check(), Ok(()));
    let mut positions = cockpit.at_rest();
    assert_eq!(
        cockpit.work(&mut positions, tuning, ControlWork::Turn(-1)),
        Err(Refused::GuardShut)
    );
    cockpit
        .work(&mut positions, tuning, ControlWork::Guard { open: true })
        .unwrap();
    cockpit
        .work(&mut positions, tuning, ControlWork::Turn(-1))
        .unwrap();
    assert_eq!(positions.turned(tuning), Some(-1));

    let (kept_at_a_line, _) = with_tuning(Some(LATCH));
    assert!(matches!(
        kept_at_a_line.check(),
        Err(CockpitError::Control { id, .. }) if id == "tuning"
    ));
}
