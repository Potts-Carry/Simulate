use super::*;

#[test]
fn a_key_is_out_or_in_and_a_knob_is_counted() {
    let key = PanelControl::key("left", "menu", "MENU");
    assert_eq!(key.signal(), Signal::state("left.menu", &["out", "in"]));
    assert_eq!(key.signal().kind.value_of("in"), Some(1.0));
    let knob = PanelControl::knob("left", "heading", "HDG");
    assert_eq!(knob.signal(), Signal::steps_turned("left.heading"));
}

#[test]
fn two_units_have_a_control_of_one_name() {
    let [one, other] = ["left", "right"].map(|unit| PanelControl::key(unit, "menu", "MENU"));
    assert_ne!(one.id(), other.id());
    assert_ne!(one.signal(), other.signal());
}

#[test]
fn the_control_that_repeats_a_name_is_found() {
    let on = |unit| PanelControl::key(unit, "menu", "MENU");
    let heading = PanelControl::knob("left", "heading", "HDG");
    let apart = [on("left"), heading, on("right")];
    assert_eq!(PanelControl::first_repeated(&apart), None);
    assert_eq!(PanelControl::first_repeated(&[]), None);
    // Of another kind and label, and still the same name.
    let again = PanelControl::knob("right", "menu", "Menu knob");
    let twice = [apart.as_slice(), &[again.clone(), on("left")]].concat();
    assert_eq!(PanelControl::first_repeated(&twice), Some(&again));
}
