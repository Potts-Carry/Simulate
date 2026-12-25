use sim_core::ControlWork::{Guard, Release, To, ToDetent};

use super::*;

#[test]
fn a_switch_moves_when_the_finger_goes_down_and_stays() {
    let mut desk = Desk::window();
    let places = desk.go_to("battery");
    assert_eq!(desk.down(7, places[1]), [ToDetent(1)]);
    assert_eq!(desk.up(7, places[1]), []);
    assert_eq!(desk.stands("battery"), Place::Detent(1));
    assert_eq!(desk.said(), ("BATTERY - ON", false));
}

#[test]
fn a_place_that_springs_back_is_held_until_the_finger_is_off() {
    for off in [Phase::Up, Phase::Cancel] {
        let mut desk = Desk::window();
        let places = desk.go_to("start.left");
        assert_eq!(desk.down(1, places[2]), [ToDetent(1), ToDetent(2)]);
        assert_eq!(desk.stands("start.left"), Place::Detent(2));
        // A finger that trembles still holds it.
        let [x, y] = places[2];
        assert_eq!(desk.drag(1, [x + 3.0, y - 3.0]), []);
        assert_eq!(works(&desk.finger(1, off, places[2])), [Release]);
        assert_ne!(desk.stands("start.left"), Place::Detent(2));
    }
}

#[test]
fn a_finger_that_slides_off_lets_go_and_does_nothing_more() {
    let mut desk = Desk::window();
    let places = desk.go_to("start.left");
    desk.down(1, places[2]);
    // Onto the place above, which it does not work either.
    assert_eq!(desk.drag(1, places[1]), [Release]);
    assert_eq!(desk.drag(1, places[2]), []);
    assert_eq!(desk.up(1, places[2]), []);
}

#[test]
fn a_control_is_let_go_of_even_before_it_is_seen_to_have_moved() {
    // The aircraft takes one place after the other and needs time for it: at the lift the
    // switch is still seen where it was.
    let mut desk = Desk::window();
    let at = desk.go_to("start.left")[2];
    let finger = |phase| PageFinger { id: 1, phase, at };
    let down = desk.with(|page, view, now| page.finger(view, now, finger(Phase::Down)));
    assert_eq!(works(&down), [ToDetent(1), ToDetent(2)]);
    desk.now = desk.now.advanced(TickSpan::from_ticks(1));
    let up = desk.with(|page, view, now| page.finger(view, now, finger(Phase::Up)));
    assert_eq!(works(&up), [Release]);
}

#[test]
fn a_guarded_control_needs_its_guard_opened_and_the_page_says_so() {
    let mut desk = Desk::window();
    let [guard, _, on] = desk.go_to("dump")[..] else {
        panic!("a guard and two places");
    };
    assert_eq!(desk.tap(on).actions, []);
    let refused = "CABIN DUMP NOT MOVED - ITS COVER IS SHUT. OPEN IT FIRST.";
    assert_eq!(desk.said(), (refused, true));
    assert!(desk.draw().says("ITS COVER IS SHUT"));
    assert_eq!(works(&desk.tap(guard)), [Guard { open: true }]);
    assert_eq!(works(&desk.tap(on)), [ToDetent(1)]);
    assert_eq!(desk.stands("dump"), Place::Detent(1));
    // The cover puts the switch to its rest when it is shut again.
    assert_eq!(works(&desk.tap(guard)), [Guard { open: false }]);
    assert_eq!(desk.stands("dump"), Place::Detent(0));
}

#[test]
fn one_finger_passes_a_guard_with_a_spring_which_shuts_behind_it() {
    let mut desk = Desk::window();
    let [guard, _, arm] = desk.go_to("standby")[..] else {
        panic!("a guard and two places");
    };
    // Lifted from the guard, the finger leaves it open.
    assert_eq!(works(&desk.tap(guard)), [Guard { open: true }]);
    assert!(desk.guard_open("standby"));
    assert_eq!(works(&desk.tap(arm)), [ToDetent(1), Release]);
    assert!(!desk.guard_open("standby"));
    assert_eq!(desk.stands("standby"), Place::Detent(1));
}

#[test]
fn a_second_finger_works_what_the_first_holds_the_guard_of() {
    let mut desk = Desk::window();
    let [guard, off, arm] = desk.go_to("standby")[..] else {
        panic!("a guard and two places");
    };
    assert_eq!(desk.down(1, guard), [Guard { open: true }]);
    assert_eq!(desk.down(2, arm), [ToDetent(1)]);
    // The guard is still held, and so stays open.
    assert_eq!(desk.up(2, arm), [Release, Guard { open: true }]);
    assert!(desk.guard_open("standby"));
    assert_eq!(desk.down(2, off), [ToDetent(0)]);
    // Now the hand is off the guard, and not off the switch.
    assert_eq!(desk.up(1, guard), []);
    assert_eq!(desk.up(2, off), [Release]);
    assert!(!desk.guard_open("standby"));
}

#[test]
fn two_fingers_work_two_controls_at_once() {
    let mut desk = Desk::window();
    let start = desk.go_to("start.left")[2];
    let battery = desk.go_to("battery")[1];
    desk.down(1, start);
    assert_eq!(desk.down(2, battery), [ToDetent(1)]);
    assert_eq!(desk.up(2, battery), []);
    assert_eq!(desk.stands("start.left"), Place::Detent(2));
    assert_eq!(desk.up(1, start), [Release]);
}

#[test]
fn a_lever_goes_with_the_finger_and_stops_at_its_latch() {
    let mut desk = Desk::window();
    let thing = desk.thing("thrust.left");
    desk.go_to("thrust.left");
    let slot = desk.with(|page, view, _| page.targets_of(view, thing))[1];
    let mm = |mm: f32| desk.page.surface.scale.px(mm);
    // The slot is 38 mm high, its ends 3 mm inside; -10 to 50 degrees lie on 32 mm.
    let at = |degrees: f32| {
        [
            slot.centre()[0],
            slot.bottom() - mm(3.0 + (degrees + 10.0) / 60.0 * 32.0),
        ]
    };
    let (idle, climbing, twenty, cut_off) = (at(0.0), at(39.0), at(20.0), at(-10.0));
    assert_eq!(desk.down(1, idle), []);
    match desk.drag(1, twenty)[..] {
        [To(value)] => assert!((value - 20.0).abs() < 1e-3, "{value}"),
        ref other => panic!("{other:?}"),
    }
    // A millimetre and less from its mark it is put to the mark.
    assert_eq!(desk.drag(1, climbing), [To(40.0)]);
    // The latch keeps it from crossing -0.5 degrees.
    assert_eq!(desk.drag(1, cut_off), [To(-0.5)]);
    let refused = "LEFT THRUST NOT MOVED - ITS LATCH IS DOWN. LIFT IT FIRST.";
    assert_eq!(desk.said(), (refused, true));
    assert_eq!(desk.up(1, cut_off), [Release]);
    // With the latch lifted it goes on, and the latch falls when it is let go.
    let latch = desk.with(|page, view, _| page.targets_of(view, thing))[0].centre();
    desk.tap(latch);
    assert_eq!(works(&desk.tap(cut_off)), [To(-10.0), Release]);
    assert!(!desk.guard_open("thrust.left"));
}

#[test]
fn a_knob_is_turned_by_its_ends_and_by_going_round() {
    let mut desk = Desk::window();
    let [down, face, up] = desk.go_to("flood")[..] else {
        panic!("two ends and a knob");
    };
    assert_eq!(works(&desk.tap(down)), []);
    assert_eq!(desk.said(), ("FLOOD LIGHT - AT ITS END", false));
    assert_eq!(works(&desk.tap(up)), [To(0.05)]);
    assert_eq!(desk.down(1, face), []);
    // Half of 60 mm to the right: half of the range more.
    let half = desk.page.surface.scale.px(30.0);
    match desk.drag(1, [face[0] + half, face[1]])[..] {
        [To(value)] => assert!((value - 0.55).abs() < 1e-5, "{value}"),
        ref other => panic!("{other:?}"),
    }
}

#[test]
fn a_breaker_is_pulled_and_pushed_in_by_the_same_touch() {
    let mut desk = Desk::window();
    let at = desk.go_to("cb.100")[0];
    let out = |desk: &mut Desk| desk.draw().texts().any(|(text, _)| text.text == "OUT");
    assert!(!out(&mut desk));
    assert_eq!(works(&desk.tap(at)), [ToDetent(1)]);
    assert!(out(&mut desk));
    assert_eq!(works(&desk.tap(at)), [ToDetent(0)]);
    assert!(!out(&mut desk));
}

#[test]
fn what_does_not_move_says_so() {
    let mut desk = Desk::window();
    let at = desk.go_to("clock")[0];
    assert_eq!(desk.tap(at).actions, []);
    assert!(desk.said().1);
}

#[test]
fn nothing_but_a_finger_on_it_works_a_control() {
    let mut desk = Desk::window();
    let at = desk.go_to("cb.20")[0];
    let before = desk.positions.clone();
    let first = desk.text("FLAPS 21");
    desk.with(|page, view, _| page.wheel(view, at, 1.0));
    // The wheel scrolled the sheet, by 6 mm.
    let scrolled = first[1] - desk.text("FLAPS 21")[1];
    assert!(
        (scrolled - desk.page.surface.scale.px(6.0)).abs() < 0.1,
        "{scrolled}"
    );
    // And so does a finger that goes down beside the breakers, on a label.
    let label = desk.text("FLAPS 21");
    assert_eq!(desk.down(1, label), []);
    assert_eq!(desk.drag(1, [label[0], label[1] - 50.0]), []);
    assert_eq!(desk.up(1, [label[0], label[1] - 50.0]), []);
    let dragged = label[1] - desk.text("FLAPS 21")[1];
    assert!((dragged - 50.0).abs() < 0.1, "{dragged}");
    assert_eq!(desk.positions, before);
}

#[test]
fn a_panel_is_chosen_by_a_tap_and_the_hands_leave_the_old_one() {
    let mut desk = Desk::window();
    let start = desk.go_to("start.left")[2];
    desk.down(1, start);
    let tab = desk.text("LIGHTS");
    assert_eq!(desk.down(2, tab), []);
    assert_eq!(desk.up(2, tab), [Release]);
    assert_eq!(desk.page.open_panel(), FOUR);
    assert_eq!(desk.up(1, start), []);
    // A finger that has moved scrolls the list of panels and opens none.
    let other = desk.text("OVERHEAD");
    desk.down(2, other);
    desk.drag(2, [other[0], other[1] - 40.0]);
    desk.up(2, [other[0], other[1] - 40.0]);
    assert_eq!(desk.page.open_panel(), FOUR);
    assert!(desk.text("OVERHEAD")[1] < other[1]);
}

#[test]
fn closing_the_page_lets_go_of_everything() {
    let mut desk = Desk::window();
    let start = desk.go_to("start.left")[2];
    desk.down(1, start);
    let close = desk.text("CLOSE");
    let answer = desk.tap_with(2, close);
    assert!(answer.closes);
    assert_eq!(works(&answer), [Release]);
    // And a guard that is held open against its spring.
    let guard = desk.go_to("standby")[0];
    desk.tap(guard);
    let actions = desk.with(|page, view, _| page.let_go(view));
    desk.carry_out(&actions);
    assert!(!desk.guard_open("standby"));
    assert_eq!(desk.with(|page, view, _| page.let_go(view)), []);
}

#[test]
fn a_checklist_is_opened_ticked_and_followed_by_taps() {
    let mut desk = Desk::window();
    let title = desk.text("BEFORE START");
    desk.tap(title);
    assert_eq!(desk.page.runner().opened(), Some(0));
    let state = |desk: &mut Desk, item| {
        desk.with(|page, view, _| page.runner().state(view, item))
            .unwrap()
    };
    // The words of an item show its control; there is none for a walk around the aircraft.
    let words = desk.text("WALK AROUND");
    desk.tap(words);
    assert_eq!(state(&mut desk, 0), ItemState::Present);
    assert_eq!(
        desk.said(),
        ("WALK AROUND - NOTHING IN THE COCKPIT SHOWS IT", false)
    );
    // The box is to the left of the words.
    let pane = desk.page.frame().pane.unwrap();
    let left = desk.page.surface.scale.px(pane.x + 5.0);
    desk.tap([left, words[1]]);
    assert_eq!(state(&mut desk, 0), ItemState::Done);
    assert_eq!(desk.page.runner().present(), Some(1));
    // An item of the cockpit is not ticked by hand: its box shows its control.
    desk.go_to("cb.0");
    let battery = desk.text("BATTERY");
    desk.tap([left, battery[1]]);
    assert_eq!(state(&mut desk, 1), ItemState::Present);
    assert_eq!(desk.page.open_panel(), KINDS);
    let on = desk.go_to("battery")[1];
    desk.tap(on);
    // The voltage is there, so the list goes on to the air source.
    assert_eq!(desk.page.runner().present(), Some(3));
}

#[test]
fn a_push_shorter_than_a_frame_counts_for_the_checklist() {
    let lists = vec![made_up::list(
        "test",
        "Test",
        sim_aircraft_systems::ChecklistKind::Normal,
        vec![made_up::item(
            "Lamps",
            "TEST",
            Some("test"),
            made_up::stands("test", "PRESSED"),
        )],
    )];
    let mut desk = Desk::window();
    desk.page = CockpitPage::new(Arc::from(lists), [1280.0, 800.0], Scale::of_window(1.0));
    desk.page.open_list(0);
    let at = desk.go_to("test")[0];
    // Down and up at one instant, before the aircraft has carried anything out.
    let answers = [Phase::Down, Phase::Up].map(|phase| {
        let finger = PageFinger { id: 1, phase, at };
        works(&desk.with(|page, view, now| page.finger(view, now, finger)))
    });
    assert_eq!(answers, [vec![ToDetent(1)], vec![Release]]);
    assert_eq!(desk.page.runner().done(0), 1);
}

impl Desk {
    fn tap_with(&mut self, id: u64, at: [f32; 2]) -> PageAnswer {
        self.finger(id, Phase::Down, at);
        self.finger(id, Phase::Up, at)
    }
}
