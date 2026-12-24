//! What an installation is refused for beyond a name that is not there.

use super::*;

fn condition_fault(done_when: Condition) -> Option<&'static str> {
    match installation(done_when).check() {
        Err(InstallationError::Condition { fault, .. }) => Some(fault),
        _ => None,
    }
}

fn bounded(least: Option<f64>, most: Option<f64>) -> Condition {
    Condition::Within {
        name: "volts".to_owned(),
        least,
        most,
    }
}

/// The sound installation with the kind and the signal of its one indicator replaced.
fn showing(kind: IndicatorKind, shows: &str) -> Installation {
    let mut installation = sound();
    let mut cockpit = (*installation.cockpit).clone();
    let meter = cockpit
        .panels
        .first_mut()
        .and_then(|panel| panel.indicators.first_mut())
        .unwrap();
    meter.kind = kind;
    meter.shows = shows.to_owned();
    installation.cockpit = Arc::new(cockpit);
    installation
}

#[test]
fn a_gauge_and_digits_show_a_quantity_only() {
    let gauge = IndicatorKind::Gauge {
        least: 0.0,
        most: 40.0,
    };
    for kind in [gauge.clone(), IndicatorKind::Digits] {
        showing(kind.clone(), "volts").check().unwrap();
        // The relay is a state: a needle over it would show its place in the list.
        assert_eq!(
            showing(kind.clone(), "relay").check(),
            Err(InstallationError::NotANumber {
                owner: "meter".to_owned(),
                name: "relay".to_owned(),
            })
        );
        assert!(matches!(
            showing(kind, "amps").check(),
            Err(InstallationError::Unknown { what: "signal", .. })
        ));
    }
    // A lamp shows states, and a quantity has none.
    let lamp = IndicatorKind::Lamp {
        colour: LampColour::Amber,
        lit_in: vec!["closed".to_owned()],
    };
    showing(lamp.clone(), "relay").check().unwrap();
    assert!(matches!(
        showing(lamp, "volts").check(),
        Err(InstallationError::Unknown { what: "state", .. })
    ));
}

#[test]
fn a_condition_that_is_always_or_never_met_is_refused() {
    let nan = f64::NAN;
    let cases = [
        (Condition::All(Vec::new()), "it is made of no conditions"),
        (Condition::Any(Vec::new()), "it is made of no conditions"),
        (bounded(None, None), "it has no bound"),
        (bounded(Some(nan), None), "a bound of it is not finite"),
        (
            bounded(Some(24.0), Some(f64::INFINITY)),
            "a bound of it is not finite",
        ),
        (
            bounded(Some(30.0), Some(24.0)),
            "its least is above its most",
        ),
        (
            Condition::Said {
                name: String::new(),
            },
            "it has no name",
        ),
    ];
    for (condition, fault) in cases {
        assert_eq!(
            condition_fault(condition.clone()),
            Some(fault),
            "{condition:?}"
        );
        // Found as deep as it lies, where `leaves` passes an empty one over.
        let deep = Condition::All(vec![
            is("relay", "closed"),
            Condition::Any(vec![stands("battery", "ON"), condition.clone()]),
        ]);
        assert_eq!(condition_fault(deep), Some(fault), "{condition:?}");
    }
    for sound in [
        bounded(Some(24.0), None),
        bounded(None, Some(30.0)),
        bounded(Some(24.0), Some(24.0)),
    ] {
        assert_eq!(installation(sound).check(), Ok(()));
    }
}

#[test]
fn a_quantity_and_a_control_with_a_range_do_not_share_a_name() {
    let mut installation = sound();
    installation.signals = Arc::from(vec![
        Signal::quantity("volts", "V"),
        Signal::state("relay", &["open", "closed"]),
        Signal::quantity("dimmer", ""),
    ]);
    installation.systems = Box::new(Still {
        period: TickSpan::MILLISECOND,
        told: vec![None, Some(0.0), Some(0.5)],
    });
    assert_eq!(
        installation.check(),
        Err(InstallationError::Twice {
            list: "quantities told and controls with a range",
            name: "dimmer".to_owned(),
        })
    );

    // A state of the name of a switch is no trouble: nothing asks for either by one word.
    let mut installation = sound();
    installation.signals = Arc::from(vec![
        Signal::quantity("volts", "V"),
        Signal::state("relay", &["open", "closed"]),
        Signal::state("battery", &["off", "on"]),
    ]);
    installation.systems = Box::new(Still {
        period: TickSpan::MILLISECOND,
        told: vec![None, Some(0.0), Some(1.0)],
    });
    assert_eq!(installation.check(), Ok(()));
}

#[test]
fn a_value_told_that_is_not_finite_is_refused_by_name() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut installation = sound();
        installation.systems = Box::new(Still {
            period: TickSpan::MILLISECOND,
            told: vec![Some(bad), Some(0.0)],
        });
        assert_eq!(
            installation.check(),
            Err(InstallationError::NotFinite {
                name: "volts".to_owned(),
            })
        );
    }
    assert_eq!(crate::not_finite(&[None, Some(0.0), Some(-1.5)]), None);
    assert_eq!(
        crate::not_finite(&[None, Some(f64::NAN), Some(f64::NAN)]),
        Some(1)
    );
}

#[test]
fn what_is_taken_has_a_name_of_its_own_and_states_that_are_some() {
    let taking = |takes: Vec<Signal>| {
        let mut installation = sound();
        installation.takes = Arc::from(takes);
        installation.check()
    };
    // A thing taken may have the name of a signal that is told.
    taking(vec![Signal::state("relay", &["open", "closed"])]).unwrap();
    taking(Vec::new()).unwrap();

    let height = || Signal::quantity("field.height", "m");
    assert_eq!(
        taking(vec![height(), height()]),
        Err(InstallationError::Twice {
            list: "things taken",
            name: "field.height".to_owned(),
        })
    );
    assert_eq!(
        taking(vec![height(), Signal::state("test", &[])]),
        Err(InstallationError::NoStates {
            name: "test".to_owned(),
        })
    );
}
