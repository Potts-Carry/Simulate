use super::*;

#[test]
fn a_state_is_read_by_its_place_in_the_list() {
    let valve = Signal::state("valve", &["closed", "moving", "open"]);
    assert_eq!(valve.kind.value_of("open"), Some(2.0));
    assert_eq!(valve.kind.state_of(1.0), Some("moving"));
    assert_eq!(valve.kind.value_of("stuck"), None);
    for no_place in [3.0, -1.0, 0.5, f64::NAN] {
        assert_eq!(valve.kind.state_of(no_place), None);
        assert!(!valve.kind.can_be(no_place));
    }
    assert!(valve.kind.can_be(2.0));
}

#[test]
fn a_quantity_has_no_states() {
    let volts = Signal::quantity("volts", "V");
    assert_eq!(volts.kind.value_of("on"), None);
    assert_eq!(volts.kind.state_of(0.0), None);
    assert!(volts.kind.can_be(-0.5));
    assert!(!volts.kind.can_be(f64::NAN));
    assert!(!volts.kind.can_be(f64::INFINITY));
}
