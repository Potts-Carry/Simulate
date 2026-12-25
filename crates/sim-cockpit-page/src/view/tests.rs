use sim_core::ControlWork;

use super::*;
use crate::made_up;

/// The made-up cockpit at rest with the made-up signals.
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

    fn put(&mut self, control: &str, work: ControlWork) {
        let id = self.cockpit.find(control).unwrap();
        self.cockpit.work(&mut self.positions, id, work).unwrap();
    }

    fn holds(&self, condition: &Condition) -> bool {
        self.view().holds(condition, &BTreeSet::new())
    }
}

fn within(name: &str, least: Option<f64>, most: Option<f64>) -> Condition {
    Condition::Within {
        name: name.to_owned(),
        least,
        most,
    }
}

#[test]
fn what_is_made_up_is_a_cockpit() {
    let scene = Scene::new();
    assert_eq!(scene.cockpit.check(), Ok(()));
    let breakers = &scene.cockpit.panels[made_up::BREAKER_PANEL];
    assert_eq!(breakers.controls.len(), 190);
    assert_eq!(scene.signals.len(), scene.told.len());
}

#[test]
fn a_control_answers_for_where_it_stands() {
    let mut scene = Scene::new();
    let on = made_up::stands("battery", "ON");
    assert!(!scene.holds(&on));
    scene.put("battery", ControlWork::ToDetent(1));
    assert!(scene.holds(&on));
    assert!(!scene.holds(&made_up::stands("battery", "NOWHERE")));
    assert!(!scene.holds(&made_up::stands("nothing", "ON")));
}

#[test]
fn bounds_hold_at_their_edges_and_for_a_control_with_a_range() {
    let mut scene = Scene::new();
    // The bus is told at 24.3 V.
    assert!(scene.holds(&within("bus.volts", Some(24.3), Some(24.3))));
    assert!(!scene.holds(&within("bus.volts", Some(24.4), None)));
    assert!(!scene.holds(&within("bus.volts", None, Some(24.2))));
    // The trim wheel stands at 0 until it is rolled to 2.
    let rolled = within("trim", Some(1.5), Some(2.5));
    assert!(!scene.holds(&rolled));
    scene.put("trim", ControlWork::To(2.0));
    assert!(scene.holds(&rolled));
}

#[test]
fn a_signal_without_a_value_holds_nothing() {
    let mut scene = Scene::new();
    // No bound that a value could be outside of: only a value is missing.
    assert!(!scene.holds(&within("bus.amps", Some(-1e9), Some(1e9))));
    assert!(scene.holds(&made_up::is("pump", "running")));
    let pump = scene.signals.iter().position(|s| s.name == "pump").unwrap();
    scene.told[pump] = None;
    assert!(!scene.holds(&made_up::is("pump", "running")));
    assert!(!scene.holds(&made_up::is("pump", "off")));
}

#[test]
fn conditions_are_made_of_others() {
    let scene = Scene::new();
    let (yes, no) = (
        made_up::stands("battery", "OFF"),
        made_up::stands("battery", "ON"),
    );
    let all = |parts: &[&Condition]| Condition::All(parts.iter().map(|&c| c.clone()).collect());
    let any = |parts: &[&Condition]| Condition::Any(parts.iter().map(|&c| c.clone()).collect());
    assert!(scene.holds(&all(&[&yes, &yes])));
    assert!(!scene.holds(&all(&[&yes, &no])));
    assert!(scene.holds(&any(&[&no, &yes])));
    assert!(!scene.holds(&any(&[&no, &no])));
}

#[test]
fn only_what_is_said_holds_as_said() {
    let scene = Scene::new();
    let doors = made_up::said("doors");
    assert!(!scene.holds(&doors));
    let said = BTreeSet::from(["doors".to_owned()]);
    assert!(scene.view().holds(&doors, &said));
    assert!(!scene.view().holds(&made_up::said("seats"), &said));
}

#[test]
fn an_item_points_at_its_control_or_at_what_it_asks() {
    let scene = Scene::new();
    let view = scene.view();
    let id = |name| Thing::Control(scene.cockpit.find(name).unwrap());
    let volts = made_up::at_least("bus.volts", 24.0);
    let named = made_up::item("a", "b", Some("battery"), volts.clone());
    assert_eq!(view.pointed_at(&named), [id("battery")]);
    // Without a control of its own, the ones its condition is about, each once.
    let two = Condition::All(vec![
        made_up::stands("flaps", "UP"),
        made_up::stands("dump", "OFF"),
        made_up::stands("flaps", "15"),
        volts.clone(),
    ]);
    let asked = made_up::item("a", "b", None, two);
    assert_eq!(view.pointed_at(&asked), [id("flaps"), id("dump")]);
    // A signal is pointed at where it is shown: the voltmeter is the first indicator.
    let shown = made_up::item("a", "b", None, volts);
    let voltmeter = Thing::Indicator { panel: 0, at: 0 };
    assert_eq!(view.pointed_at(&shown), [voltmeter]);
    let unseen = made_up::item("a", "b", None, made_up::said("doors"));
    assert_eq!(view.pointed_at(&unseen), []);
}
