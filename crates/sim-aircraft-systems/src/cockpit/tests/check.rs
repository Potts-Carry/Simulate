use super::*;

/// The fault `check` finds in the test cockpit after `spoil` has been at it.
fn fault_after(spoil: impl FnOnce(&mut Cockpit)) -> Result<(), CockpitError> {
    let mut cockpit = cockpit();
    spoil(&mut cockpit);
    cockpit.check()
}

fn control_fault(spoil: impl FnOnce(&mut Control)) -> Option<String> {
    match fault_after(|cockpit| spoil(&mut cockpit.panels[0].controls[0])) {
        Err(CockpitError::Control { id, .. }) => Some(id),
        _ => None,
    }
}

#[test]
fn a_name_stands_once() {
    assert_eq!(
        fault_after(|cockpit| cockpit.panels[0].controls[1].id = "battery".to_owned()),
        Err(CockpitError::Twice {
            id: "battery".to_owned()
        })
    );
    assert_eq!(
        fault_after(|cockpit| cockpit.panels[0].controls[1].id = String::new()),
        Err(CockpitError::Nameless {
            panel: "main".to_owned()
        })
    );
    assert_eq!(
        fault_after(|cockpit| cockpit.panels.push(Panel {
            id: "main".to_owned(),
            ..Panel::default()
        })),
        Err(CockpitError::Twice {
            id: "main".to_owned()
        })
    );
    // An indicator and a control do not share a name either.
    assert_eq!(
        fault_after(|cockpit| cockpit.panels[0].indicators.push(Indicator {
            id: "battery".to_owned(),
            label: String::new(),
            kind: IndicatorKind::Digits,
            shows: "volts".to_owned(),
            source: String::new(),
        })),
        Err(CockpitError::Twice {
            id: "battery".to_owned()
        })
    );
}

#[test]
fn a_control_has_places_it_can_stand_at() {
    let battery = Some("battery".to_owned());
    assert_eq!(
        control_fault(|control| control.travel = detents(&[], 0)),
        battery
    );
    assert_eq!(
        control_fault(|control| control.travel = detents(&[("OFF", false), ("ON", false)], 2)),
        battery
    );
    assert_eq!(
        control_fault(|control| control.travel = detents(&[("OFF", true), ("ON", false)], 0)),
        battery
    );
    assert_eq!(
        control_fault(|control| control.travel = detents(&[("ON", false), ("ON", false)], 0)),
        battery
    );
    for (least, most) in [
        (1.0, 1.0),
        (2.0, 1.0),
        (f64::NAN, 1.0),
        (0.0, f64::INFINITY),
    ] {
        let range = Travel::Range {
            least,
            most,
            unit: String::new(),
            marks: Vec::new(),
        };
        assert_eq!(control_fault(|control| control.travel = range), battery);
    }
}

/// The name of the control refused when it has a range from 0 to 10 with `marks`, each
/// given as name, value and catch.
fn with_marks(marks: &[(&str, f64, f64)]) -> Option<String> {
    let marks = marks
        .iter()
        .map(|&(name, at, catch)| Mark {
            name: name.to_owned(),
            at,
            catch,
        })
        .collect();
    control_fault(|control| {
        control.travel = Travel::Range {
            least: 0.0,
            most: 10.0,
            unit: String::new(),
            marks,
        };
    })
}

#[test]
fn a_control_stands_at_one_mark_at_most() {
    let battery = Some("battery".to_owned());
    assert_eq!(with_marks(&[("A", 2.0, 0.9), ("B", 4.0, 0.9)]), None);
    // A lever at 3.0 would stand at both.
    assert_eq!(with_marks(&[("A", 2.0, 1.0), ("B", 4.0, 1.0)]), battery);
    assert_eq!(with_marks(&[("A", 2.0, 0.5), ("B", 4.0, 1.6)]), battery);
    // Only neighbours can meet once the marks lie in order and each catch is checked.
    assert_eq!(
        with_marks(&[("A", 1.0, 0.4), ("B", 2.0, 0.4), ("C", 3.0, 0.7)]),
        battery
    );
}

#[test]
fn the_marks_of_a_range_lie_in_it_from_the_least_upwards() {
    assert_eq!(with_marks(&[("A", 0.0, 0.1), ("B", 10.0, 0.1)]), None);
    let battery = Some("battery".to_owned());
    assert_eq!(with_marks(&[("A", 5.0, 0.1), ("B", 4.0, 0.1)]), battery);
    assert_eq!(with_marks(&[("A", 5.0, 0.1), ("B", 5.0, 0.1)]), battery);
    assert_eq!(with_marks(&[("A", 11.0, 0.1)]), battery);
    assert_eq!(with_marks(&[("A", 5.0, -0.1)]), battery);
    assert_eq!(with_marks(&[("A", 4.0, 0.1), ("A", 5.0, 0.1)]), battery);
}

#[test]
fn a_guard_guards_something_that_moves() {
    let battery = Some("battery".to_owned());
    assert_eq!(
        control_fault(|control| {
            control.travel = Travel::Fixed;
            control.guard = Some(COVER);
        }),
        battery
    );
    assert_eq!(
        control_fault(|control| {
            control.guard = Some(Guard {
                keeps: Keeps::Crossing(f64::NAN),
                ..LATCH
            });
        }),
        battery
    );
    assert_eq!(
        control_fault(|control| {
            control.travel = Travel::Range {
                least: 0.0,
                most: 1.0,
                unit: String::new(),
                marks: Vec::new(),
            };
            control.guard = Some(COVER);
        }),
        battery
    );
    assert_eq!(control_fault(|control| control.guard = Some(COVER)), None);
}

#[test]
fn a_lamp_and_an_indicator_show_something() {
    let lamp = |shows: &str, lit_in: &[&str]| Lamp {
        caption: "ON".to_owned(),
        colour: LampColour::Green,
        shows: shows.to_owned(),
        lit_in: lit_in.iter().map(|&state| state.to_owned()).collect(),
    };
    let battery = Some("battery".to_owned());
    assert_eq!(
        control_fault(|control| control.lamps.push(lamp("", &["on"]))),
        battery
    );
    assert_eq!(
        control_fault(|control| control.lamps.push(lamp("relay", &[]))),
        battery
    );
    assert_eq!(
        control_fault(|control| control.lamps.push(lamp("relay", &["on"]))),
        None
    );

    let shown = |kind: IndicatorKind, shows: &str| {
        fault_after(|cockpit| {
            cockpit.panels[0].indicators.push(Indicator {
                id: "meter".to_owned(),
                label: "VOLTS".to_owned(),
                kind,
                shows: shows.to_owned(),
                source: String::new(),
            });
        })
    };
    let gauge = |least, most| IndicatorKind::Gauge { least, most };
    assert_eq!(shown(gauge(0.0, 40.0), "volts"), Ok(()));
    assert!(matches!(
        shown(gauge(0.0, 40.0), ""),
        Err(CockpitError::Indicator { .. })
    ));
    assert!(matches!(
        shown(gauge(40.0, 0.0), "volts"),
        Err(CockpitError::Indicator { .. })
    ));
    let dark = IndicatorKind::Lamp {
        colour: LampColour::Red,
        lit_in: Vec::new(),
    };
    assert!(matches!(
        shown(dark, "fire"),
        Err(CockpitError::Indicator { .. })
    ));
}
