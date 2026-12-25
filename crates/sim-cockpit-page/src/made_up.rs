//! A cockpit made up for the tests and the pictures: a control of every kind with every
//! kind of guard and travel, a large breaker panel, a panel of four switches, every kind of
//! indicator, and three checklists. No aircraft has it.

use sim_aircraft_systems::{
    Checklist, ChecklistKind, Cockpit, Condition, Control, ControlKind, Detent, Guard, GuardKind,
    Indicator, IndicatorKind, Item, Keeps, Lamp, LampColour, Mark, Panel, Signal, SignalKind,
    Travel,
};

// The path is written out because the example takes this file in by its own path.
#[path = "made_up/kinds.rs"]
mod kinds;

const SOURCE: &str = "made up";
/// How many breakers the large panel has.
pub(crate) const BREAKERS: usize = 190;

fn is_held(name: &str) -> (&str, bool) {
    match name.strip_prefix('*') {
        Some(name) => (name, true),
        None => (name, false),
    }
}

/// Detents called `names`, at rest at `rest`; a star before a name makes it spring back.
pub(crate) fn detents(names: &[&str], rest: u8) -> Travel {
    Travel::Detents {
        places: names
            .iter()
            .map(|name| {
                let (name, springs_back) = is_held(name);
                Detent {
                    name: name.to_owned(),
                    springs_back,
                }
            })
            .collect(),
        rest,
    }
}

/// A range in `unit` with marks, each with a name, a value and a catch.
pub(crate) fn range(least: f64, most: f64, unit: &str, marks: &[(&str, f64, f64)]) -> Travel {
    Travel::Range {
        least,
        most,
        unit: unit.to_owned(),
        marks: marks
            .iter()
            .map(|&(name, at, catch)| Mark {
                name: name.to_owned(),
                at,
                catch,
            })
            .collect(),
    }
}

/// A control without guard and lamps.
pub(crate) fn control(id: &str, label: &str, kind: ControlKind, travel: Travel) -> Control {
    Control {
        id: id.to_owned(),
        label: label.to_owned(),
        kind,
        travel,
        guard: None,
        lamps: Vec::new(),
        role: None,
        source: SOURCE.to_owned(),
    }
}

/// `control` behind a guard.
pub(crate) fn guarded(control: Control, kind: GuardKind, keeps: Keeps) -> Control {
    let detents = matches!(control.travel, Travel::Detents { .. });
    Control {
        guard: Some(Guard {
            kind,
            keeps,
            shuts_to_rest: detents && kind == GuardKind::Cover,
        }),
        ..control
    }
}

/// `control` with a lamp for each caption, colour, signal and state.
fn lit(control: Control, lamps: &[(&str, LampColour, &str, &str)]) -> Control {
    Control {
        lamps: lamps
            .iter()
            .map(|&(caption, colour, shows, state)| Lamp {
                caption: caption.to_owned(),
                colour,
                shows: shows.to_owned(),
                lit_in: vec![state.to_owned()],
            })
            .collect(),
        ..control
    }
}

/// An indicator of the signal `shows`.
pub(crate) fn indicator(id: &str, label: &str, kind: IndicatorKind, shows: &str) -> Indicator {
    Indicator {
        id: id.to_owned(),
        label: label.to_owned(),
        kind,
        shows: shows.to_owned(),
        source: SOURCE.to_owned(),
    }
}

/// A panel.
pub(crate) fn panel(
    id: &str,
    title: &str,
    controls: Vec<Control>,
    indicators: Vec<Indicator>,
) -> Panel {
    Panel {
        id: id.to_owned(),
        title: title.to_owned(),
        controls,
        indicators,
    }
}

fn breakers() -> Vec<Control> {
    const WORDS: [&str; 8] = [
        "LEFT FUEL PUMP",
        "PITOT HEAT",
        "NAV 1",
        "CABIN DOOR MONITOR",
        "ENGINE FIRE DETECT",
        "FLAPS",
        "ANTISKID",
        "INSTRUMENT FLOOD",
    ];
    (0..BREAKERS)
        .zip(WORDS.iter().cycle())
        .map(|(n, word)| {
            let label = format!("{word} {n}");
            let travel = detents(&["IN", "OUT"], 0);
            control(&format!("cb.{n}"), &label, ControlKind::Breaker, travel)
        })
        .collect()
}

fn four() -> Vec<Control> {
    ["Taxi", "Landing", "Beacon", "Strobe"]
        .map(|name| {
            let id = format!("light.{}", name.to_lowercase());
            control(&id, name, ControlKind::Toggle, detents(&["OFF", "ON"], 0))
        })
        .into()
}

/// The panel with a control of every kind.
pub(crate) const KINDS: usize = 0;
/// The panel with the breakers.
pub(crate) const BREAKER_PANEL: usize = 1;
/// The panel with four switches.
pub(crate) const FOUR: usize = 2;

/// The cockpit.
pub(crate) fn cockpit() -> Cockpit {
    let mut panels = vec![
        panel("main", "Main panel", kinds::controls(), kinds::gauges()),
        panel("cb", "Right circuit breaker panel", breakers(), Vec::new()),
        panel("lights", "Lights", four(), Vec::new()),
    ];
    for (id, title) in [
        ("glareshield", "Glareshield"),
        ("overhead", "Overhead"),
        ("quadrant", "Throttle quadrant"),
        ("pedestal", "Pedestal aft"),
        ("console", "Left side console"),
        ("tilt", "Left tilt panel"),
        ("cabin", "Cabin and entry door"),
        ("outside", "Outside"),
    ] {
        let one = control(
            &format!("{id}.one"),
            "Spare",
            ControlKind::Toggle,
            detents(&["OFF", "ON"], 0),
        );
        panels.push(panel(id, title, vec![one], Vec::new()));
    }
    Cockpit { panels }
}

/// The signals, each with a value.
const SIGNALS: [(&str, &[&str], Option<f64>); 12] = [
    ("bus.volts", &[], Some(24.3)),
    ("bus.amps", &[], None),
    ("cabin.temperature", &[], Some(294.6)),
    ("oxygen", &[], None),
    ("pump", &["off", "running"], Some(1.0)),
    ("oil", &["normal", "low"], Some(1.0)),
    ("valve", &["open", "shut"], Some(1.0)),
    ("door", &["open", "shut"], None),
    ("caution", &["off", "on"], Some(1.0)),
    ("fire.left", &["none", "burning"], Some(0.0)),
    ("bottle", &["spent", "armed"], Some(1.0)),
    ("starter", &["off", "running"], Some(0.0)),
];

/// The signals and what they tell, in one order.
pub(crate) fn signals() -> (Vec<Signal>, Vec<Option<f64>>) {
    let units = ["V", "A", "K", "%"];
    let mut units = units.iter();
    SIGNALS
        .iter()
        .map(|&(name, states, value)| {
            let signal = match units.next() {
                Some(unit) if states.is_empty() => Signal::quantity(name, unit),
                _ => Signal::state(name, states),
            };
            (signal, value)
        })
        .unzip()
}

/// The value that stands for `state` of the signal called `name`.
pub(crate) fn value_of(signals: &[Signal], name: &str, state: &str) -> Option<f64> {
    let signal = signals.iter().find(|signal| signal.name == name)?;
    match &signal.kind {
        SignalKind::State { .. } => signal.kind.value_of(state),
        SignalKind::Quantity { .. } => None,
    }
}

/// The control `control` stands at `at`.
pub(crate) fn stands(control: &str, at: &str) -> Condition {
    Condition::Stands {
        control: control.to_owned(),
        at: at.to_owned(),
    }
}

/// The signal `name` is in `state`.
pub(crate) fn is(name: &str, state: &str) -> Condition {
    Condition::Is {
        name: name.to_owned(),
        state: state.to_owned(),
    }
}

/// `name` is at least `least`.
pub(crate) fn at_least(name: &str, least: f64) -> Condition {
    Condition::Within {
        name: name.to_owned(),
        least: Some(least),
        most: None,
    }
}

/// The crew says `name`.
pub(crate) fn said(name: &str) -> Condition {
    Condition::Said {
        name: name.to_owned(),
    }
}

/// An item that points at `control`.
pub(crate) fn item(call: &str, answer: &str, control: Option<&str>, done_when: Condition) -> Item {
    Item {
        call: call.to_owned(),
        answer: answer.to_owned(),
        done_when,
        control: control.map(str::to_owned),
        source: SOURCE.to_owned(),
        assumed: false,
    }
}

/// A checklist.
pub(crate) fn list(id: &str, title: &str, kind: ChecklistKind, items: Vec<Item>) -> Checklist {
    Checklist {
        id: id.to_owned(),
        title: title.to_owned(),
        kind,
        items,
    }
}

/// The checklists: one normal, one abnormal, one emergency.
pub(crate) fn checklists() -> Vec<Checklist> {
    let assumed = |item: Item| Item {
        assumed: true,
        ..item
    };
    let before = vec![
        item("Walk around", "COMPLETE", None, said("walk_around")),
        item("Battery", "ON", Some("battery"), stands("battery", "ON")),
        item(
            "Bus voltage",
            "24 volts or more",
            None,
            at_least("bus.volts", 24.0),
        ),
        assumed(item(
            "Air source selector and cabin dump switch",
            "BOTH and guarded",
            Some("source"),
            Condition::All(vec![stands("source", "BOTH"), stands("dump", "OFF")]),
        )),
        item("Flaps", "UP", Some("flaps"), stands("flaps", "UP")),
        item("Doors", "CLOSED", None, said("doors")),
        assumed(item(
            "Left engine",
            "START",
            Some("start.left"),
            is("starter", "running"),
        )),
        item(
            "Left thrust lever",
            "IDLE",
            Some("thrust.left"),
            stands("thrust.left", "IDLE"),
        ),
    ];
    let low = vec![item("Voltage", "CHECK", None, at_least("bus.volts", 20.0))];
    let fire = vec![
        item(
            "Thrust lever",
            "CUT OFF",
            Some("thrust.left"),
            stands("thrust.left", "CUT OFF"),
        ),
        item(
            "Fire button",
            "PUSHED",
            Some("fire.left"),
            stands("fire.left", "PUSHED"),
        ),
    ];
    vec![
        list(
            "before_start",
            "Before start",
            ChecklistKind::Normal,
            before,
        ),
        list("low_volts", "Low bus voltage", ChecklistKind::Abnormal, low),
        list(
            "fire",
            "Engine fire on the ground",
            ChecklistKind::Emergency,
            fire,
        ),
    ]
}
