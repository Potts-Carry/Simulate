use super::*;
use crate::Why;

fn takes() -> Vec<Signal> {
    vec![
        Signal::state("lamp.ask", &["no", "yes"]),
        Signal::quantity("field.height", "m"),
    ]
}

#[test]
fn what_is_asked_stands_at_its_place_until_something_else_is() {
    let mut asks = Asks::among(
        &takes(),
        vec![
            Signal::quantity("field.height", "m"),
            Signal::state("lamp.ask", &["no", "yes"]),
        ],
    );
    assert!(asks.untaken().is_empty());
    assert_eq!(asks.values(), [None, None], "nothing asked yet");
    assert!(asks.set(0, Some(212.0)));
    assert!(asks.set(1, Some(1.0)));
    assert_eq!(asks.values(), [Some(1.0), Some(212.0)]);
    assert!(asks.set(1, None));
    assert_eq!(asks.values(), [None, Some(212.0)]);
    assert!(!asks.set(2, Some(1.0)), "past the last");
}

#[test]
fn what_the_aircraft_does_not_take_as_wanted_is_never_asked() {
    let mut asks = Asks::among(
        &takes(),
        vec![
            Signal::quantity("field.heigth", "m"),
            Signal::quantity("field.height", "ft"),
        ],
    );
    assert!(!asks.set(0, Some(212.0)));
    assert!(!asks.set(1, Some(700.0)));
    assert_eq!(asks.values(), [None, None]);
    let whys: Vec<Why> = asks.untaken().iter().map(Untold::why).collect();
    assert_eq!(whys, [Why::NoSuchName, Why::OtherUnit]);
}

#[test]
fn an_aircraft_that_takes_nothing_is_asked_nothing() {
    let mut asks = Asks::among(&[], vec![Signal::quantity("field.height", "m")]);
    assert!(!asks.set(0, Some(212.0)));
    assert!(asks.values().is_empty());
    assert_eq!(asks.signals().len(), 1);
}
