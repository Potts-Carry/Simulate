use super::*;

#[test]
fn every_step_is_read_once_with_its_direction() {
    let mut knob = StepsTurned::default();
    let read: Vec<i32> = [7.0, 7.0, 8.0, 12.0, 9.0, 9.0]
        .into_iter()
        .map(|told| knob.since_last(Some(told)))
        .collect();
    assert_eq!(read, [0, 0, 1, 4, -3, 0]);
}

#[test]
fn a_knob_that_tells_nothing_is_read_anew_from_where_it_stands_then() {
    let mut knob = StepsTurned::default();
    assert_eq!(knob.since_last(Some(2.0)), 0);
    assert_eq!(knob.since_last(None), 0);
    assert_eq!(knob.since_last(Some(5.0)), 0);
    assert_eq!(knob.since_last(Some(4.0)), -1);
}
