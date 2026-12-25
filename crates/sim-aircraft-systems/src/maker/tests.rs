use sim_core::AntiIceControls;

use super::*;
use crate::{
    CockpitEffect, Control, ControlId, ControlKind, Detent, Effects, Indicator, IndicatorKind,
    Lamp, LampColour, Panel, Place, SystemsInput,
};

/// Systems that do nothing and tell what they were given to tell.
#[derive(Clone)]
struct Still {
    period: TickSpan,
    told: Vec<Option<f64>>,
}

impl InstalledSystems for Still {
    fn period(&self) -> TickSpan {
        self.period
    }

    fn begin(&mut self, _input: &SystemsInput<'_>, _effects: &mut Effects) {}

    fn step(&mut self, _input: &SystemsInput<'_>, _effects: &mut Effects) {}

    fn copy(&self) -> Box<dyn InstalledSystems> {
        Box::new(self.clone())
    }

    fn signals(&self) -> &[Option<f64>] {
        &self.told
    }
}

fn switch() -> Control {
    Control {
        id: "battery".to_owned(),
        label: "BATT".to_owned(),
        kind: ControlKind::Toggle,
        travel: Travel::Detents {
            places: ["OFF", "ON"]
                .iter()
                .map(|&name| Detent {
                    name: name.to_owned(),
                    springs_back: false,
                })
                .collect(),
            rest: 0,
        },
        guard: None,
        lamps: vec![Lamp {
            caption: "ON".to_owned(),
            colour: LampColour::Green,
            shows: "relay".to_owned(),
            lit_in: vec!["closed".to_owned()],
        }],
        role: None,
        source: "made for the test".to_owned(),
    }
}

fn knob() -> Control {
    Control {
        id: "dimmer".to_owned(),
        label: "DIM".to_owned(),
        kind: ControlKind::Knob,
        travel: Travel::Range {
            least: 0.0,
            most: 1.0,
            unit: String::new(),
            marks: Vec::new(),
        },
        guard: None,
        lamps: Vec::new(),
        role: None,
        source: "made for the test".to_owned(),
    }
}

fn item(done_when: Condition) -> Item {
    Item {
        call: "Battery".to_owned(),
        answer: "ON".to_owned(),
        done_when,
        control: Some("battery".to_owned()),
        source: "made for the test".to_owned(),
        assumed: true,
    }
}

fn stands(control: &str, at: &str) -> Condition {
    Condition::Stands {
        control: control.to_owned(),
        at: at.to_owned(),
    }
}

fn within(name: &str) -> Condition {
    Condition::Within {
        name: name.to_owned(),
        least: Some(24.0),
        most: None,
    }
}

fn is(name: &str, state: &str) -> Condition {
    Condition::Is {
        name: name.to_owned(),
        state: state.to_owned(),
    }
}

/// A battery switch with a lamp, a knob, a voltmeter, two signals and one checklist
/// whose only item is done when `done_when` holds.
fn installation(done_when: Condition) -> Installation {
    let cockpit = Cockpit {
        panels: vec![Panel {
            id: "main".to_owned(),
            title: "Main".to_owned(),
            controls: vec![switch(), knob()],
            indicators: vec![Indicator {
                id: "meter".to_owned(),
                label: "VOLTS".to_owned(),
                kind: IndicatorKind::Gauge {
                    least: 0.0,
                    most: 40.0,
                },
                shows: "volts".to_owned(),
                source: "made for the test".to_owned(),
            }],
        }],
    };
    let positions = cockpit.at_rest();
    Installation {
        cockpit: Arc::new(cockpit),
        positions,
        checklists: Arc::from(vec![Checklist {
            id: "before_start".to_owned(),
            title: "Before start".to_owned(),
            kind: crate::ChecklistKind::Normal,
            items: vec![item(done_when)],
        }]),
        wiring: ModelWiring {
            read: vec!["model/speed".to_owned()],
            set: vec!["model/valve".to_owned()],
        },
        signals: Arc::from(vec![
            Signal::quantity("volts", "V"),
            Signal::state("relay", &["open", "closed"]),
        ]),
        takes: Arc::from(vec![
            Signal::state("relay", &["open", "closed"]),
            Signal::quantity("field.height", "m"),
        ]),
        systems: Box::new(Still {
            period: TickSpan::MILLISECOND,
            told: vec![None, Some(0.0)],
        }),
    }
}

fn sound() -> Installation {
    installation(Condition::All(vec![
        stands("battery", "ON"),
        Condition::Any(vec![within("volts"), within("dimmer")]),
        is("relay", "closed"),
        Condition::Said {
            name: "chocks_removed".to_owned(),
        },
    ]))
}

fn unknown_what(done_when: Condition) -> Option<&'static str> {
    match installation(done_when).check() {
        Err(InstallationError::Unknown { what, .. }) => Some(what),
        _ => None,
    }
}

#[test]
fn a_sound_installation_can_be_flown() {
    let sound = sound();
    assert_eq!(sound.check(), Ok(()));
    assert_eq!(sound.signal("relay").map(|(place, _)| place), Some(1));
    assert!(sound.signal("amps").is_none());
}

#[test]
fn what_the_cockpit_cannot_be_is_refused_with_the_cockpits_reason() {
    let mut spoilt = sound();
    let mut cockpit = (*spoilt.cockpit).clone();
    cockpit.panels[0].controls[1].id = "battery".to_owned();
    spoilt.cockpit = Arc::new(cockpit);
    assert_eq!(
        spoilt.check(),
        Err(InstallationError::Cockpit(CockpitError::Twice {
            id: "battery".to_owned()
        }))
    );
}

#[test]
fn positions_of_another_cockpit_are_refused() {
    let mut spoilt = sound();
    spoilt.positions = Positions::default();
    assert_eq!(spoilt.check(), Err(InstallationError::Positions));

    // A control put where it has no place is found too.
    let mut spoilt = sound();
    let mut cockpit = (*spoilt.cockpit).clone();
    let knob = cockpit.find("dimmer").unwrap();
    let mut positions = cockpit.at_rest();
    cockpit
        .apply(
            &mut positions,
            &CockpitEffect::Move {
                control: knob,
                to: Place::At(1.0),
            },
        )
        .unwrap();
    if let Travel::Range { most, .. } = &mut cockpit.panels[0].controls[1].travel {
        *most = 0.5;
    }
    spoilt.cockpit = Arc::new(cockpit);
    spoilt.positions = positions;
    assert_eq!(spoilt.check(), Err(InstallationError::Positions));
    assert_eq!(
        knob,
        ControlId {
            panel: 0,
            control: 1
        }
    );
}

#[test]
fn systems_that_step_in_no_time_are_refused() {
    let mut spoilt = sound();
    spoilt.systems = Box::new(Still {
        period: TickSpan::ZERO,
        told: vec![None, None],
    });
    assert_eq!(spoilt.check(), Err(InstallationError::NoPeriod));
}

/// The list and the name `check` finds twice after `spoil` has been at a sound
/// installation.
fn twice(spoil: impl Fn(&mut Installation)) -> Option<(&'static str, String)> {
    let mut spoilt = sound();
    spoil(&mut spoilt);
    match spoilt.check() {
        Err(InstallationError::Twice { list, name }) => Some((list, name)),
        _ => None,
    }
}

#[test]
fn a_name_stands_once_in_every_list() {
    assert_eq!(
        twice(|spoilt| spoilt.wiring.set.push("model/valve".to_owned())),
        Some(("properties set", "model/valve".to_owned()))
    );
    assert_eq!(
        twice(|spoilt| spoilt.wiring.read.push(String::new())),
        Some(("properties read", String::new()))
    );
    assert_eq!(
        twice(|spoilt| {
            spoilt.signals = Arc::from(vec![
                Signal::quantity("volts", "V"),
                Signal::quantity("volts", "V"),
            ]);
        }),
        Some(("signals", "volts".to_owned()))
    );
    // A property may be both read and set: those are two lists.
    assert_eq!(
        twice(|spoilt| spoilt.wiring.read.push("model/valve".to_owned())),
        None
    );
}

#[test]
fn the_signals_listed_are_the_signals_told() {
    let mut spoilt = sound();
    spoilt.systems = Box::new(Still {
        period: TickSpan::MILLISECOND,
        told: vec![None],
    });
    assert_eq!(
        spoilt.check(),
        Err(InstallationError::SignalCount { told: 1, listed: 2 })
    );

    let mut spoilt = sound();
    spoilt.signals = Arc::from(vec![
        Signal::quantity("volts", "V"),
        Signal::state("relay", &[]),
    ]);
    assert_eq!(
        spoilt.check(),
        Err(InstallationError::NoStates {
            name: "relay".to_owned()
        })
    );
}

#[test]
fn a_lamp_and_an_indicator_show_what_is_told() {
    let with_signals = |signals: Vec<Signal>| {
        let mut spoilt = sound();
        spoilt.signals = Arc::from(signals);
        match spoilt.check() {
            Err(InstallationError::Unknown { owner, what, name }) => Some((owner, what, name)),
            _ => None,
        }
    };
    // The lamp of the switch is lit in a state the signal does not have.
    assert_eq!(
        with_signals(vec![
            Signal::quantity("volts", "V"),
            Signal::state("relay", &["open", "shut"]),
        ]),
        Some(("battery".to_owned(), "state", "closed".to_owned()))
    );
    // The lamp shows a quantity, which has no states at all.
    assert_eq!(
        with_signals(vec![
            Signal::quantity("volts", "V"),
            Signal::quantity("relay", "V"),
        ]),
        Some(("battery".to_owned(), "state", "closed".to_owned()))
    );
    // The meter shows a signal nobody tells.
    assert_eq!(
        with_signals(vec![
            Signal::quantity("amps", "A"),
            Signal::state("relay", &["open", "closed"]),
        ]),
        Some(("meter".to_owned(), "signal", "volts".to_owned()))
    );
}

#[test]
fn an_item_names_what_is_there() {
    assert_eq!(unknown_what(stands("battery", "ON")), None);
    assert_eq!(unknown_what(stands("generator", "ON")), Some("control"));
    assert_eq!(unknown_what(stands("battery", "START")), Some("place"));
    assert_eq!(unknown_what(is("relay", "welded")), Some("state"));
    assert_eq!(unknown_what(is("valve", "open")), Some("signal"));
    // A range is asked of a quantity or of a control that has one, and of nothing else.
    assert_eq!(unknown_what(within("volts")), None);
    assert_eq!(unknown_what(within("dimmer")), None);
    assert_eq!(
        unknown_what(within("relay")),
        Some("quantity or control with a range")
    );
    assert_eq!(
        unknown_what(within("battery")),
        Some("quantity or control with a range")
    );
    // What lies inside another condition is looked at too.
    let deep = Condition::Any(vec![
        stands("battery", "ON"),
        Condition::All(vec![is("valve", "open")]),
    ]);
    assert_eq!(unknown_what(deep), Some("signal"));

    let mut spoilt = sound();
    let mut lists = spoilt.checklists.to_vec();
    lists[0].items[0].control = Some("generator".to_owned());
    spoilt.checklists = Arc::from(lists);
    assert!(matches!(
        spoilt.check(),
        Err(InstallationError::Unknown {
            what: "control",
            ..
        })
    ));
}

#[test]
fn the_parts_of_a_condition_come_in_the_order_they_are_written() {
    let sound = sound();
    let leaves = sound.checklists[0].items[0].done_when.leaves();
    assert_eq!(leaves.len(), 5);
    assert_eq!(leaves[0], &stands("battery", "ON"));
    assert_eq!(leaves[1], &within("volts"));
    assert_eq!(leaves[2], &within("dimmer"));
    assert_eq!(leaves[3], &is("relay", "closed"));
    assert!(matches!(leaves[4], Condition::Said { .. }));
}

#[test]
fn a_statement_is_whole_and_starts_empty() {
    let wiring = ModelWiring {
        read: vec!["a".to_owned()],
        set: vec!["b".to_owned(), "c".to_owned()],
    };
    assert_eq!(wiring.reads("a"), Some(0));
    assert_eq!(wiring.sets("c"), Some(1));
    assert_eq!(wiring.sets("a"), None);

    let mut effects = Effects::for_wiring(&wiring);
    assert_eq!(effects.model, vec![None, None]);
    assert!(effects.hold(1, 0.5));
    assert!(!effects.hold(2, 0.5));
    effects.protection.pitot_heat = true;
    effects.cockpit.push(CockpitEffect::Move {
        control: ControlId {
            panel: 0,
            control: 0,
        },
        to: Place::Detent(1),
    });
    assert_eq!(effects.model, vec![None, Some(0.5)]);

    effects.clear();
    assert_eq!(effects, Effects::for_wiring(&wiring));
    assert_eq!(effects.protection, AntiIceControls::default());
}

mod refused;

#[test]
fn a_package_maker_still_receives_the_package_id() {
    struct Legacy;
    impl SystemsMaker for Legacy {
        fn builds(&self, aircraft: &str) -> bool {
            aircraft == "trainer"
        }

        fn install(
            &self,
            aircraft: &str,
            _: &FlightStart,
        ) -> Result<Installation, InstallationError> {
            assert!(self.builds(aircraft));
            Ok(sound())
        }
    }
    let tail = Tail {
        aircraft: "trainer",
        livery: "school",
        registration: "TEST",
    };
    let start = FlightStart {
        engines: EngineStartMode::ColdAndDark,
        airborne: false,
        seed: 0,
    };
    Legacy
        .install_for_tail(&tail, &start)
        .unwrap()
        .check()
        .unwrap();
}
