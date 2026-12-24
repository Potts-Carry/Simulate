use super::*;

#[test]
fn what_is_asked_is_read_by_its_place() {
    let asked = Asked {
        values: &[Some(1.0), None],
        servos: None,
    };
    assert_eq!(asked.value(0), Some(1.0));
    assert_eq!(asked.value(1), None);
    assert_eq!(asked.value(2), None, "past the last");
    assert_eq!(Asked::default().value(0), None, "no avionics installed");
}
