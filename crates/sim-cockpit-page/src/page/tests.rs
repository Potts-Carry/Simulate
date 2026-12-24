use sim_aircraft_systems::{Cockpit, Place, Signal};
use sim_core::{ControlWork, TickSpan};

use super::*;
use crate::drawing::{Shape, Text};
use crate::made_up::{self, BREAKER_PANEL, FOUR, KINDS};
use crate::runner::ItemState;

mod fingers;
mod picture;

/// The surfaces a page has to be good on: their pixels, and how many make a logical one.
const SURFACES: [([f32; 2], f64); 5] = [
    ([1280.0, 800.0], 1.0),
    ([2560.0, 1600.0], 1.0),
    ([2560.0, 1600.0], 2.0),
    ([1640.0, 2360.0], 2.0),
    ([1170.0, 2532.0], 3.0),
];

/// A page with a cockpit behind it that carries out what the page asks for, one tick later.
struct Desk {
    cockpit: Cockpit,
    positions: Positions,
    signals: Vec<Signal>,
    told: Vec<Option<f64>>,
    now: SimInstant,
    page: CockpitPage,
}

impl Desk {
    fn new((size, factor): ([f32; 2], f64)) -> Self {
        let cockpit = made_up::cockpit();
        let positions = cockpit.at_rest();
        let (signals, told) = made_up::signals();
        let lists = Arc::from(made_up::checklists());
        let page = CockpitPage::new(lists, size, Scale::of_window(factor));
        Self {
            cockpit,
            positions,
            signals,
            told,
            now: SimInstant::START,
            page,
        }
    }

    /// On a window of 1280 by 800 pixels.
    fn window() -> Self {
        Self::new(SURFACES[0])
    }

    /// Does something with the page and what it sees.
    fn with<T>(
        &mut self,
        what: impl FnOnce(&mut CockpitPage, &CockpitView<'_>, SimInstant) -> T,
    ) -> T {
        let view = CockpitView {
            cockpit: &self.cockpit,
            positions: &self.positions,
            signals: &self.signals,
            told: &self.told,
        };
        what(&mut self.page, &view, self.now)
    }

    /// Carries `actions` out, as the aircraft does, and goes on by a tick.
    fn carry_out(&mut self, actions: &[CrewAction]) {
        for action in actions {
            self.cockpit.carry_out(&mut self.positions, action).unwrap();
        }
        self.now = self.now.advanced(TickSpan::from_ticks(1));
        self.with(|page, view, now| page.update(view, now));
    }

    /// A finger does something, and the aircraft what comes of it.
    fn finger(&mut self, id: u64, phase: Phase, at: [f32; 2]) -> PageAnswer {
        let answer =
            self.with(|page, view, now| page.finger(view, now, PageFinger { id, phase, at }));
        self.carry_out(&answer.actions);
        answer
    }

    fn down(&mut self, id: u64, at: [f32; 2]) -> Vec<ControlWork> {
        works(&self.finger(id, Phase::Down, at))
    }

    fn drag(&mut self, id: u64, at: [f32; 2]) -> Vec<ControlWork> {
        works(&self.finger(id, Phase::Move, at))
    }

    fn up(&mut self, id: u64, at: [f32; 2]) -> Vec<ControlWork> {
        works(&self.finger(id, Phase::Up, at))
    }

    /// Puts a finger down and lifts it at the same place.
    fn tap(&mut self, at: [f32; 2]) -> PageAnswer {
        let mut answer = self.finger(1, Phase::Down, at);
        let lifted = self.finger(1, Phase::Up, at);
        answer.actions.extend(lifted.actions);
        answer.closes |= lifted.closes;
        answer
    }

    fn thing(&self, control: &str) -> Thing {
        Thing::Control(self.cockpit.find(control).unwrap())
    }

    /// Goes to `control`, and returns the middle of each place a finger works it at: of its
    /// guard first, where it has one.
    fn go_to(&mut self, control: &str) -> Vec<[f32; 2]> {
        let thing = self.thing(control);
        self.with(|page, view, _| {
            assert_eq!(page.show(view, thing), []);
            let targets = page.targets_of(view, thing);
            targets.iter().map(Rect::centre).collect()
        })
    }

    fn stands(&self, control: &str) -> Place {
        let id = self.cockpit.find(control).unwrap();
        self.positions.standing(id).unwrap().at
    }

    fn guard_open(&self, control: &str) -> bool {
        let id = self.cockpit.find(control).unwrap();
        self.positions.standing(id).unwrap().guard_open
    }

    fn draw(&mut self) -> Drawing {
        self.with(|page, view, _| page.draw(view))
    }

    /// The middle of the text `words` on the page.
    fn text(&mut self, words: &str) -> [f32; 2] {
        let drawing = self.draw();
        let text = drawing.texts().find(|(text, _)| text.text == words);
        text.map(|(text, _)| text.extent().centre()).unwrap()
    }

    fn said(&self) -> (&str, bool) {
        self.page.answer().unwrap()
    }
}

/// What was asked of the controls, without which of them.
fn works(answer: &PageAnswer) -> Vec<ControlWork> {
    let works = answer.actions.iter().map(|action| match action {
        CrewAction::WorkControl { work, .. } => *work,
        other => panic!("{other:?}"),
    });
    works.collect()
}

#[test]
fn a_page_shows_any_panel_and_scrolls_to_what_it_is_to_show() {
    for surface in SURFACES {
        let mut desk = Desk::new(surface);
        for name in [
            "cb.189",
            "battery",
            "clock",
            "light.taxi",
            "cb.0",
            "outside.one",
        ] {
            let thing = desk.thing(name);
            desk.go_to(name);
            let place = desk
                .with(|page, view, _| page.place_of(view, thing))
                .unwrap();
            let whole = desk.with(|page, view, _| {
                let frame = page.frame();
                page.sheet(view, &frame).layout.place(thing).unwrap()
            });
            // As high as it is laid out, so all of it is seen.
            let scale = desk.page.surface.scale;
            assert!(
                (place.h - scale.px(whole.h)).abs() < 0.1,
                "{name} on {surface:?}"
            );
            assert_eq!(desk.page.open_panel(), thing.panel());
        }
    }
}

#[test]
fn a_checklist_goes_on_while_the_cockpit_is_worked() {
    let mut desk = Desk::window();
    assert!(desk.page.open_list(2));
    assert!(!desk.page.open_list(3));
    assert_eq!(desk.page.runner().present(), Some(0));
    let id = desk.cockpit.find("thrust.left").unwrap();
    let work = |work| CrewAction::WorkControl {
        panel_id: id.panel,
        control_id: id.control,
        work,
    };
    desk.carry_out(&[
        work(ControlWork::Guard { open: true }),
        work(ControlWork::To(-10.0)),
    ]);
    assert_eq!(desk.page.runner().present(), Some(1));
}
