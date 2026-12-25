use sim_aircraft_systems::{Cockpit, Positions, Signal};
use sim_core::{ControlWork, TickSpan};

use super::*;
use crate::made_up;
use crate::page::Phase;
use crate::scale::Scale;
use crate::view::Thing;

/// A window with an aircraft behind it.
struct Window {
    cockpit: Cockpit,
    positions: Positions,
    signals: Vec<Signal>,
    told: Vec<Option<f64>>,
    lists: Arc<[Checklist]>,
    flight: u64,
    now: SimInstant,
    size: [f32; 2],
    desk: PageDesk,
}

impl Window {
    fn new() -> Self {
        let cockpit = made_up::cockpit();
        let positions = cockpit.at_rest();
        let (signals, told) = made_up::signals();
        Self {
            cockpit,
            positions,
            signals,
            told,
            lists: Arc::from(made_up::checklists()),
            flight: 1,
            now: SimInstant::START,
            size: [1280.0, 800.0],
            desk: PageDesk::default(),
        }
    }

    fn with<T>(&mut self, what: impl FnOnce(&mut PageDesk, &Flown<'_>, Surface) -> T) -> T {
        let flown = Flown {
            flight: self.flight,
            view: CockpitView {
                cockpit: &self.cockpit,
                positions: &self.positions,
                signals: &self.signals,
                told: &self.told,
            },
            lists: &self.lists,
            now: self.now,
        };
        let surface = Surface {
            size: self.size,
            scale: Scale::of_window(1.0),
            insets: [0.0; 4],
        };
        what(&mut self.desk, &flown, surface)
    }

    /// One frame: the aircraft carries `actions` out, and the page follows.
    fn frame(&mut self, actions: &[CrewAction]) {
        for action in actions {
            self.cockpit.carry_out(&mut self.positions, action).unwrap();
        }
        self.now = self.now.advanced(TickSpan::from_ticks(1));
        self.with(|desk, flown, surface| desk.step(Some(flown), surface));
    }

    fn toggle(&mut self) -> Vec<CrewAction> {
        self.with(|desk, flown, _| desk.toggle(Some(flown)))
    }

    fn drawn(&mut self) -> Option<Drawing> {
        self.with(|desk, flown, _| desk.draw(Some(flown)))
    }

    fn finger(&mut self, phase: Phase, at: [f32; 2]) -> Vec<CrewAction> {
        let finger = PageFinger { id: 7, phase, at };
        self.with(|desk, flown, _| desk.finger(Some(flown), finger))
    }

    /// Shows `control` on the page and returns where a finger works it.
    fn target(&mut self, control: &str) -> [f32; 2] {
        let thing = Thing::Control(self.cockpit.find(control).unwrap());
        self.with(|desk, flown, _| {
            let page = desk.page.as_mut().unwrap();
            assert_eq!(page.show(&flown.view, thing), []);
            page.targets_of(&flown.view, thing).last().unwrap().centre()
        })
    }
}

fn releases(actions: &[CrewAction]) -> usize {
    let is_release = |action: &&CrewAction| {
        matches!(
            action,
            CrewAction::WorkControl {
                work: ControlWork::Release,
                ..
            }
        )
    };
    actions.iter().filter(is_release).count()
}

#[test]
fn without_systems_nothing_opens_the_page() {
    let mut window = Window::new();
    assert_eq!(window.desk.toggle(None), []);
    assert!(!window.desk.is_open());
    window.with(|desk, _, surface| desk.step(None, surface));
    assert!(window.desk.page().is_none());
    assert!(window.desk.draw(None).is_none());
}

#[test]
fn a_page_that_was_never_opened_is_not_there() {
    let mut window = Window::new();
    window.frame(&[]);
    assert!(window.desk.page().is_none());
    assert!(window.drawn().is_none());
}

#[test]
fn the_page_opens_and_closes_and_keeps_its_place() {
    let mut window = Window::new();
    window.toggle();
    assert!(window.desk.is_open());
    // It has no size before the first frame, and nothing is drawn or worked till then.
    assert!(window.drawn().is_none());
    assert_eq!(window.finger(Phase::Down, [600.0, 400.0]), []);
    window.frame(&[]);
    let size = window.drawn().map(|drawing| drawing.size);
    assert_eq!(size, Some([1280.0, 800.0]));

    window.target("outside.one");
    let panel = usize::from(window.cockpit.find("outside.one").unwrap().panel);
    assert_ne!(panel, 0, "another panel than the one a page begins with");
    assert_eq!(window.desk.page().unwrap().open_panel(), panel);
    window.toggle();
    window.frame(&[]);
    assert!(!window.desk.is_open());
    assert!(window.drawn().is_none());
    window.toggle();
    window.frame(&[]);
    assert_eq!(window.desk.page().unwrap().open_panel(), panel);
}

#[test]
fn the_page_follows_the_size_of_the_window() {
    let mut window = Window::new();
    window.toggle();
    window.frame(&[]);
    window.size = [900.0, 1300.0];
    window.frame(&[]);
    assert_eq!(window.drawn().unwrap().size, [900.0, 1300.0]);
}

#[test]
fn a_closed_page_goes_on_with_its_checklist_and_takes_no_finger() {
    let mut window = Window::new();
    window.toggle();
    window.frame(&[]);
    let at = window.target("battery");
    // The fire list asks for the left thrust lever at CUT OFF.
    assert!(window.desk.page.as_mut().unwrap().open_list(2));
    window.toggle();
    assert_eq!(window.finger(Phase::Down, at), []);
    let id = window.cockpit.find("thrust.left").unwrap();
    let work = |work| CrewAction::WorkControl {
        panel_id: id.panel,
        control_id: id.control,
        work,
    };
    assert_eq!(window.desk.page().unwrap().runner().present(), Some(0));
    window.frame(&[
        work(ControlWork::Guard { open: true }),
        work(ControlWork::To(-10.0)),
    ]);
    assert_eq!(window.desk.page().unwrap().runner().present(), Some(1));
}

#[test]
fn closing_and_losing_the_focus_take_the_hands_off() {
    for closes in [true, false] {
        let mut window = Window::new();
        window.toggle();
        window.frame(&[]);
        let latch = {
            let thing = Thing::Control(window.cockpit.find("thrust.left").unwrap());
            window.with(|desk, flown, _| {
                let page = desk.page.as_mut().unwrap();
                page.show(&flown.view, thing);
                page.targets_of(&flown.view, thing)
                    .first()
                    .unwrap()
                    .centre()
            })
        };
        // A latch with a spring stays open for the lever until the hand leaves the page.
        let opened = window.finger(Phase::Down, latch);
        assert_eq!(opened.len(), 1);
        window.frame(&opened);
        let gone = window.with(|desk, flown, _| {
            if closes {
                desk.close(Some(flown))
            } else {
                desk.let_go(Some(flown))
            }
        });
        assert_eq!((gone.len(), releases(&gone)), (1, 1));
        assert_eq!(window.desk.is_open(), !closes);
        window.frame(&gone);
        let id = window.cockpit.find("thrust.left").unwrap();
        assert!(!window.positions.standing(id).unwrap().guard_open);
    }
}

#[test]
fn the_close_key_of_the_page_closes_it() {
    let mut window = Window::new();
    window.toggle();
    window.frame(&[]);
    let drawing = window.drawn().unwrap();
    let key = drawing.texts().find(|(text, _)| text.text == "CLOSE");
    let at = key.map(|(text, _)| text.extent().centre()).unwrap();
    window.finger(Phase::Down, at);
    assert!(window.desk.is_open());
    window.finger(Phase::Up, at);
    assert!(!window.desk.is_open());
}

#[test]
fn another_flight_has_a_page_of_its_own() {
    let mut window = Window::new();
    window.toggle();
    window.frame(&[]);
    assert!(window.desk.page.as_mut().unwrap().open_list(0));
    let at = window.target("battery");

    window.flight = 2;
    // Between the start of the flight and its first frame the old page is not worked.
    assert_eq!(window.finger(Phase::Down, at), []);
    assert!(window.drawn().is_none());
    window.frame(&[]);
    assert!(window.desk.is_open());
    assert!(window.drawn().is_some());
    assert_eq!(window.desk.page().unwrap().runner().open_list(), None);

    // An aircraft without systems: the page is gone, and does not come back by itself.
    window.with(|desk, _, surface| desk.step(None, surface));
    assert!(!window.desk.is_open());
    window.frame(&[]);
    assert!(window.drawn().is_none());
}
