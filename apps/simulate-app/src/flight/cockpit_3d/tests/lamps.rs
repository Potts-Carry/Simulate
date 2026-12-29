//! The lamps on the panel, which the avionics light.

use sim_avionics_bay::{LampLight, PanelLamp};

use super::*;
use crate::bench::{Bench, Unplaced};
use crate::equipment::Equipment;
use crate::tests::two_axis::TwoAxis;
use crate::tests::two_axis::panel::TwoAxisPanel;

/// The model has a key and four lamps: one called as the key is, one of two parts, and two on
/// no key, the last of them of avionics that are not aboard.
const PLACES: &str = r#"{"schema_version":1,"controls":[{"id":"radio.one","avionics":true}],
    "lamps":[
    {"id":"radio.one","prims":["/R/One"]},
    {"id":"radio.two","prims":["/R/TwoLeft","/R/TwoRight"]},
    {"id":"beacon.outer","prims":["/B/Outer"]},
    {"id":"beacon.inner","prims":["/B/Inner"]}]}"#;
const DARK: [f32; 3] = [0.0; 3];
const WHITE: [f32; 3] = [1.0; 3];

fn lamp(id: &str) -> PanelLamp {
    let (unit, name) = id.split_once('.').unwrap();
    PanelLamp::new(unit, name, name)
}

/// N642SP with avionics that have a key and these `lamps`, in a cockpit with those of
/// [`PLACES`].
fn with_lamps(lamps: &[&str]) -> Flight {
    let mut flight = Flight::new().unwrap();
    let key = PanelControl::key("radio", "one", "ONE");
    let maker = TwoAxisMaker::for_livery("n642sp")
        .with_controls(vec![key])
        .with_lamps(lamps.iter().map(|id| lamp(id)).collect());
    flight.equip(vec![Rc::new(maker)]).unwrap();
    flight.select_livery("c172s", "n642sp").unwrap();
    flight.restart().unwrap();
    flight.place_controls(Some(PLACES));
    flight
}

/// Has the avionics light their lamps as `light` says.
fn light(flight: &mut Flight, light: &[LampLight]) {
    let set = TwoAxis::of_mut(flight.avionics_mut().unwrap());
    set.state.lamps = light.to_vec();
}

/// The light of the lamp part at `prim`.
fn seen(flight: &Flight, prim: &str) -> [f32; 3] {
    let lit = flight.lit_lamps();
    let place = lit.prims.iter().position(|path| path == prim);
    lit.light[place.unwrap_or_else(|| panic!("no lamp at {prim}"))]
}

#[test]
fn every_part_of_a_lamp_is_lit_as_the_avionics_say() {
    let mut flight = with_lamps(&["beacon.outer", "radio.two", "third.one", "radio.one"]);
    assert_eq!(flight.unplaced_lamps(), ["third.one"]);
    let parts = [
        "/R/One",
        "/R/TwoLeft",
        "/R/TwoRight",
        "/B/Outer",
        "/B/Inner",
    ];
    assert_eq!(flight.lit_lamps().prims, parts);
    for part in parts {
        assert_eq!(seen(&flight, part), DARK, "{part}");
    }
    let blue = LampLight {
        brightness: 0.5,
        colour: [0.0, 0.5, 1.0],
    };
    let third = LampLight::white(1.0);
    light(&mut flight, &[blue, LampLight::white(7.0), third]);
    let now = parts.map(|part| seen(&flight, part));
    // The avionics say nothing of the last of their lamps, and do not have the inner beacon.
    assert_eq!(now, [DARK, WHITE, WHITE, [0.0, 0.25, 0.5], DARK]);
}

#[test]
fn the_lamps_go_back_with_the_flight_and_out_with_the_power() {
    let mut flight = with_lamps(&["radio.one"]);
    wait(&mut flight, 1.0);
    light(&mut flight, &[LampLight::white(1.0)]);
    wait(&mut flight, 4.0);
    light(&mut flight, &[LampLight::default()]);
    wait(&mut flight, 4.0);
    assert_eq!(seen(&flight, "/R/One"), DARK);
    assert!(flight.rewind_by_seconds(5.0).unwrap() > 4.0);
    assert_eq!(seen(&flight, "/R/One"), WHITE);
    flight.switch_avionics_off();
    assert_eq!(seen(&flight, "/R/One"), DARK);
}

/// Which of two lamps of one name is meant, nobody knows.
#[test]
fn avionics_that_name_a_lamp_twice_have_none() {
    let mut flight = with_lamps(&["radio.one", "radio.two", "radio.one"]);
    light(&mut flight, &[LampLight::white(1.0); 3]);
    assert_eq!(flight.unplaced_lamps(), Vec::<String>::new());
    for part in ["/R/One", "/R/TwoLeft"] {
        assert_eq!(seen(&flight, part), DARK, "{part}");
    }
}

#[test]
fn the_bench_tells_what_has_no_place_in_the_cockpit() {
    let maker = TwoAxisMaker::for_livery("n642sp")
        .with_controls(vec![
            PanelControl::key("main_display", "menu", "MENU"),
            PanelControl::key("nowhere", "menu", "MENU"),
        ])
        .with_lamps(vec![lamp("nowhere.one"), lamp("nowhere.two")]);
    let equipment = Equipment::default();
    let equipment = equipment.with(Rc::new(maker), Box::new(TwoAxisPanel::default()));
    let mut bench = Bench::new(equipment).unwrap();
    bench.wear("n642sp").unwrap();
    bench.restart().unwrap();
    let unplaced = Unplaced {
        controls: vec!["nowhere.menu".to_owned()],
        lamps: vec!["nowhere.one".to_owned(), "nowhere.two".to_owned()],
    };
    assert_eq!(bench.unplaced(), unplaced);
    // Without avionics there is nothing to place.
    bench.wear("n172sp").unwrap();
    bench.restart().unwrap();
    assert_eq!(bench.unplaced(), Unplaced::default());
}
