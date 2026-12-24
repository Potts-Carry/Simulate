use super::*;
use crate::Why;

fn told() -> Vec<Signal> {
    vec![
        Signal::quantity("bus.volts", "V"),
        Signal::state("valve", &["closed", "moving", "open"]),
        Signal::quantity("spool.speed", "%"),
    ]
}

#[test]
fn a_signal_is_found_once_and_read_by_its_place() {
    let wanted = Wanted::among(
        &told(),
        vec![
            Signal::quantity("spool.speed", "%"),
            Signal::quantity("bus.volts", "V"),
            Signal::state("valve", &["closed", "moving", "open"]),
        ],
    );
    assert!(wanted.untold().is_empty());
    assert_eq!(wanted.signals().len(), 3);

    let values = [Some(27.5), Some(2.0), Some(61.0)];
    assert_eq!(wanted.read(&values, 0), Some(61.0));
    assert_eq!(wanted.read(&values, 1), Some(27.5));
    assert_eq!(wanted.read(&values, 2), Some(2.0));
    assert_eq!(wanted.read(&values, 3), None, "past the last");

    // A sensor without power tells nothing, and the others go on.
    let values = [None, Some(0.0), Some(61.0)];
    assert_eq!(wanted.read(&values, 1), None);
    assert_eq!(wanted.read(&values, 2), Some(0.0));
}

#[test]
fn what_is_not_told_as_it_is_wanted_reads_as_nothing_and_is_named() {
    let misspelt = Signal::quantity("bus.volt", "V");
    let other_unit = Signal::quantity("spool.speed", "1");
    let other_states = Signal::state("valve", &["closed", "open"]);
    let other_kind = Signal::state("bus.volts", &["dead", "live"]);
    let wanted = Wanted::among(
        &told(),
        vec![
            misspelt.clone(),
            Signal::quantity("bus.volts", "V"),
            other_unit.clone(),
            other_states.clone(),
            other_kind.clone(),
        ],
    );
    let values = [Some(27.5), Some(1.0), Some(61.0)];
    for nth in [0, 2, 3, 4] {
        assert_eq!(wanted.read(&values, nth), None, "{nth}");
    }
    assert_eq!(wanted.read(&values, 1), Some(27.5));
    let untold = wanted.untold();
    let wants: Vec<&Signal> = untold.iter().map(|untold| &untold.wanted).collect();
    assert_eq!(wants, [&misspelt, &other_unit, &other_states, &other_kind]);
    let whys: Vec<Why> = untold.iter().map(Untold::why).collect();
    let expected = [
        Why::NoSuchName,
        Why::OtherUnit,
        Why::OtherStates,
        Why::OtherKind,
    ];
    assert_eq!(whys, expected);
    let said: Vec<String> = untold.iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        [
            "`bus.volt`: the aircraft has no signal of that name",
            "`spool.speed`: wanted in `1`, and the aircraft has it in `%`",
            "`valve`: wanted with the states closed, open, and the aircraft has it with the states closed, moving, open",
            "`bus.volts`: wanted with the states dead, live, and the aircraft has it in `V`",
        ]
    );
}

#[test]
fn the_same_states_in_another_order_are_other_states() {
    let turned = Signal::state("valve", &["open", "moving", "closed"]);
    let wanted = Wanted::among(&told(), vec![turned]);
    assert_eq!(wanted.read(&[Some(27.5), Some(0.0), Some(61.0)], 0), None);
    let whys: Vec<Why> = wanted.untold().iter().map(Untold::why).collect();
    assert_eq!(whys, [Why::OtherStates]);

    let quantity = Signal::quantity("valve", "1");
    let wanted = Wanted::among(&told(), vec![quantity]);
    let whys: Vec<Why> = wanted.untold().iter().map(Untold::why).collect();
    assert_eq!(whys, [Why::OtherKind]);
}

#[test]
fn an_aircraft_that_tells_nothing_leaves_every_signal_untold() {
    let wants = vec![
        Signal::quantity("bus.volts", "V"),
        Signal::state("valve", &["closed", "open"]),
    ];
    let wanted = Wanted::among(&[], wants.clone());
    assert_eq!(wanted.read(&[], 0), None);
    assert_eq!(wanted.read(&[], 1), None);
    let untold = wanted.untold();
    assert_eq!(untold.len(), 2);
    for (untold, want) in untold.iter().zip(&wants) {
        assert_eq!((&untold.wanted, untold.why()), (want, Why::NoSuchName));
    }
    assert!(Wanted::among(&told(), Vec::new()).untold().is_empty());
}

#[test]
fn fewer_values_than_signals_read_as_nothing() {
    let wanted = Wanted::among(&told(), vec![Signal::quantity("spool.speed", "%")]);
    assert_eq!(wanted.read(&[Some(27.5)], 0), None);
}
