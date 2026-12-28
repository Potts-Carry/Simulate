use super::*;

#[test]
fn a_lamp_gives_off_its_colour_at_its_brightness() {
    assert_eq!(LampLight::default().emission(), [0.0; 3]);
    assert_eq!(LampLight::white(1.0).emission(), [1.0; 3]);
    let blue = LampLight {
        brightness: 0.5,
        colour: [0.0, 0.5, 1.0],
    };
    assert_eq!(blue.emission(), [0.0, 0.25, 0.5]);
}

#[test]
fn what_is_no_number_is_dark_and_what_is_too_much_is_full() {
    for (brightness, share) in [
        (-0.1, 0.0),
        (7.0, 1.0),
        (1.0e300, 1.0),
        (f64::NAN, 0.0),
        (f64::INFINITY, 0.0),
        (f64::NEG_INFINITY, 0.0),
    ] {
        let light = LampLight::white(brightness);
        assert_eq!(light.emission(), [share; 3], "{brightness}");
    }
    let broken = LampLight {
        brightness: 1.0,
        colour: [f32::NAN, 3.0, -1.0],
    };
    assert_eq!(broken.emission(), [0.0, 1.0, 0.0]);
    let infinite = LampLight {
        brightness: 1.0,
        colour: [f32::INFINITY, 0.5, f32::NEG_INFINITY],
    };
    assert_eq!(infinite.emission(), [0.0, 0.5, 0.0]);
}

#[test]
fn the_lamp_that_repeats_a_name_is_found() {
    let [one, other] = ["left", "right"].map(|unit| PanelLamp::new(unit, "menu", "Menu"));
    assert_eq!(one.id(), "left.menu");
    let apart = [one.clone(), other.clone()];
    assert_eq!(PanelLamp::first_repeated(&apart), None);
    assert_eq!(PanelLamp::first_repeated(&[]), None);
    // Under another label, and still the same name.
    let again = PanelLamp::new("right", "menu", "Another");
    let twice = [one, other, again.clone()];
    assert_eq!(PanelLamp::first_repeated(&twice), Some(&again));
}
