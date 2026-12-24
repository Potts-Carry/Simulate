use sim_aircraft_systems::{ChecklistKind, Cockpit, Positions, Signal};
use sim_core::{ControlWork, TickSpan};

use super::*;
use crate::made_up::{self, at_least, is, item, list, said, stands};

struct Scene {
    cockpit: Cockpit,
    positions: Positions,
    signals: Vec<Signal>,
    told: Vec<Option<f64>>,
}

impl Scene {
    fn new() -> Self {
        let cockpit = made_up::cockpit();
        let (signals, told) = made_up::signals();
        Self {
            positions: cockpit.at_rest(),
            cockpit,
            signals,
            told,
        }
    }

    fn view(&self) -> CockpitView<'_> {
        CockpitView {
            cockpit: &self.cockpit,
            positions: &self.positions,
            signals: &self.signals,
            told: &self.told,
        }
    }

    fn put(&mut self, control: &str, place: u8) {
        let id = self.cockpit.find(control).unwrap();
        let work = ControlWork::ToDetent(place);
        self.cockpit.work(&mut self.positions, id, work).unwrap();
    }

    fn let_go(&mut self, control: &str) {
        let id = self.cockpit.find(control).unwrap();
        let work = ControlWork::Release;
        self.cockpit.work(&mut self.positions, id, work).unwrap();
    }
}

fn at(second: u64) -> SimInstant {
    SimInstant::START.advanced(TickSpan::from_seconds_and_subsec_ticks(second, 0))
}

/// Battery on, the lamp test pressed, the doors said, the flaps down.
fn runner() -> ChecklistRunner {
    let items = vec![
        item("Battery", "ON", None, stands("battery", "ON")),
        item("Lamps", "TEST", None, stands("test", "PRESSED")),
        item("Doors", "CLOSED", None, said("doors")),
        item("Flaps", "35", None, stands("flaps", "35")),
    ];
    let other = vec![item("Voltage", "24", None, at_least("bus.volts", 20.0))];
    let mut runner = ChecklistRunner::new(Arc::from(vec![
        list("one", "One", ChecklistKind::Normal, items),
        list("two", "Two", ChecklistKind::Abnormal, other),
    ]));
    assert!(runner.open(0));
    runner
}

fn states(runner: &ChecklistRunner, scene: &Scene) -> Vec<ItemState> {
    (0..4)
        .map(|item| runner.state(&scene.view(), item).unwrap())
        .collect()
}

#[test]
fn an_item_is_done_when_its_condition_holds_in_its_turn() {
    use ItemState::{Ahead, Done, Later, Present};
    let (mut scene, mut runner) = (Scene::new(), runner());
    assert_eq!(runner.update(&scene.view(), at(1)), 0);
    assert_eq!(states(&runner, &scene), [Present, Later, Later, Later]);
    // The last one is done first: it is seen to be so, and is not done.
    scene.put("flaps", 2);
    assert_eq!(runner.update(&scene.view(), at(2)), 0);
    assert_eq!(states(&runner, &scene), [Present, Later, Later, Ahead]);
    // It is not so any more before its turn: nothing is left of it.
    scene.put("flaps", 0);
    assert_eq!(states(&runner, &scene), [Present, Later, Later, Later]);
    scene.put("battery", 1);
    assert_eq!(runner.update(&scene.view(), at(3)), 1);
    assert_eq!(states(&runner, &scene), [Done, Present, Later, Later]);
    assert_eq!(runner.done_at(0), Some(at(3)));
    assert_eq!(runner.done_at(1), None);
    assert_eq!(runner.present(), Some(1));
}

#[test]
fn a_done_item_stays_done_and_is_seen_to_have_lapsed() {
    use ItemState::{Done, Lapsed, Present};
    let (mut scene, mut runner) = (Scene::new(), runner());
    scene.put("battery", 1);
    scene.put("test", 1);
    assert_eq!(runner.update(&scene.view(), at(1)), 2);
    // The button springs back as buttons do.
    scene.let_go("test");
    runner.update(&scene.view(), at(2));
    assert_eq!(states(&runner, &scene)[..3], [Done, Lapsed, Present]);
    assert_eq!(runner.present(), Some(2));
    scene.put("battery", 0);
    runner.update(&scene.view(), at(3));
    assert_eq!(states(&runner, &scene)[..3], [Lapsed, Lapsed, Present]);
    // Put right again, it is as it was, and was done when it was done.
    scene.put("battery", 1);
    assert_eq!(states(&runner, &scene)[..3], [Done, Lapsed, Present]);
    assert_eq!(runner.done_at(0), Some(at(1)));
}

#[test]
fn what_the_crew_says_is_ticked_by_hand_and_nothing_else_is() {
    use ItemState::{Ahead, Done, Lapsed, Later, Present};
    let (mut scene, mut runner) = (Scene::new(), runner());
    // Only the third asks the crew.
    assert_eq!([0, 1, 3, 4].map(|item| runner.tick(item)), [false; 4]);
    // Ticked before its turn, and the tick taken back.
    assert!(runner.tick(2));
    assert_eq!(states(&runner, &scene), [Present, Later, Ahead, Later]);
    assert!(runner.tick(2));
    assert_eq!(states(&runner, &scene), [Present, Later, Later, Later]);
    scene.put("battery", 1);
    scene.put("test", 1);
    assert_eq!(runner.update(&scene.view(), at(1)), 2);
    assert_eq!(runner.present(), Some(2));
    assert!(runner.tick(2));
    assert_eq!(runner.update(&scene.view(), at(2)), 1);
    assert_eq!(states(&runner, &scene), [Done, Done, Done, Present]);
    // A tick taken back from a done item leaves it done and lapsed.
    assert!(runner.tick(2));
    assert_eq!(states(&runner, &scene), [Done, Done, Lapsed, Present]);
}

#[test]
fn a_finished_list_keeps_its_end_until_it_is_begun_anew() {
    let (mut scene, mut runner) = (Scene::new(), runner());
    scene.put("battery", 1);
    scene.put("test", 1);
    runner.tick(2);
    runner.update(&scene.view(), at(4));
    assert_eq!((runner.done(0), runner.finished_at(0)), (3, None));
    scene.put("flaps", 2);
    // Three items were passed at second 4, the last at second 9.
    assert_eq!(runner.update(&scene.view(), at(9)), 1);
    assert_eq!(runner.finished_at(0), Some(at(9)));
    assert_eq!(runner.present(), None);
    runner.close();
    scene.put("flaps", 0);
    assert_eq!(runner.update(&scene.view(), at(10)), 0);
    assert!(runner.open(0));
    runner.update(&scene.view(), at(11));
    assert_eq!(runner.finished_at(0), Some(at(9)));
    assert_eq!(runner.state(&scene.view(), 3), Some(ItemState::Lapsed));
    runner.restart();
    assert_eq!((runner.done(0), runner.finished_at(0)), (0, None));
    // The tick went with the rest: battery and lamp test are so, the doors are not said.
    assert_eq!(runner.update(&scene.view(), at(12)), 2);
    assert_eq!(runner.present(), Some(2));
}

#[test]
fn only_the_open_list_goes_on_and_a_closed_one_keeps_its_place() {
    let (mut scene, mut runner) = (Scene::new(), runner());
    scene.put("battery", 1);
    runner.update(&scene.view(), at(1));
    assert!(runner.open(1));
    scene.put("test", 1);
    // The second list asks for a voltage that is there.
    assert_eq!(runner.update(&scene.view(), at(2)), 1);
    assert_eq!((runner.done(0), runner.done(1)), (1, 1));
    assert_eq!(runner.finished_at(1), Some(at(2)));
    scene.let_go("test");
    assert!(runner.open(0));
    assert_eq!(runner.update(&scene.view(), at(3)), 0);
    assert_eq!(runner.present(), Some(1));
    assert!(!runner.open(2));
    assert_eq!(runner.opened(), Some(0));
}

#[test]
fn a_signal_that_loses_its_value_leaves_the_item_open() {
    let mut scene = Scene::new();
    let items = vec![item("Pump", "RUNNING", None, is("pump", "running"))];
    let lists = vec![list("one", "One", ChecklistKind::Normal, items)];
    let mut runner = ChecklistRunner::new(Arc::from(lists));
    runner.open(0);
    let pump = scene.signals.iter().position(|s| s.name == "pump").unwrap();
    scene.told[pump] = None;
    assert_eq!(runner.update(&scene.view(), at(1)), 0);
    scene.told[pump] = made_up::value_of(&scene.signals, "pump", "running");
    assert_eq!(runner.update(&scene.view(), at(2)), 1);
}
