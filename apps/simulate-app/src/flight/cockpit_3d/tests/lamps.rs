//! The lamps on the panel, which the avionics light.

use sim_avionics_bay::{LampLight, PanelLamp};
use sim_maplibre::PartRole;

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
/// The lamps of N642SP: a light above every key of the mode controller and of the audio panel,
/// called as the key is, the lenses of the marker beacons and the bars of the volume's scale.
const N642SP: [&str; 40] = [
    "audio_panel.hear_auxiliary",
    "audio_panel.hear_com1",
    "audio_panel.hear_com2",
    "audio_panel.hear_nav1",
    "audio_panel.hear_nav2",
    "audio_panel.intercom_copilot",
    "audio_panel.intercom_passengers",
    "audio_panel.intercom_pilot",
    "audio_panel.marker",
    "audio_panel.marker_inner",
    "audio_panel.marker_middle",
    "audio_panel.marker_outer",
    "audio_panel.mic_com1",
    "audio_panel.mic_com2",
    "audio_panel.music1",
    "audio_panel.music2",
    "audio_panel.play",
    "audio_panel.scale_1",
    "audio_panel.scale_2",
    "audio_panel.scale_3",
    "audio_panel.scale_4",
    "audio_panel.scale_5",
    "audio_panel.scale_6",
    "audio_panel.scale_7",
    "audio_panel.scale_8",
    "audio_panel.speaker",
    "audio_panel.squelch",
    "audio_panel.telephone",
    "mode_controller.airspeed_mode",
    "mode_controller.altitude_mode",
    "mode_controller.approach_mode",
    "mode_controller.autopilot",
    "mode_controller.director",
    "mode_controller.heading_mode",
    "mode_controller.level",
    "mode_controller.nav_mode",
    "mode_controller.track_mode",
    "mode_controller.vertical_nav_mode",
    "mode_controller.vertical_speed_mode",
    "mode_controller.yaw_damper",
];
const DARK: [f32; 3] = [0.0; 3];
const WHITE: [f32; 3] = [1.0; 3];

fn lamp(id: &str) -> PanelLamp {
    let (unit, name) = id.split_once('.').unwrap();
    PanelLamp::new(unit, name, name)
}

/// N642SP with avionics that have a key and these `lamps`, in a cockpit with those of
/// [`PLACES`].
fn with_lamps(lamps: &[&str]) -> Flight {
    let mut flight = in_the_glass_tail(lamps);
    flight.place_controls(Some(PLACES));
    flight
}

/// N642SP as it is, with avionics that have a key and these `lamps`.
fn in_the_glass_tail(lamps: &[&str]) -> Flight {
    let mut flight = Flight::new().unwrap();
    let key = PanelControl::key("radio", "one", "ONE");
    let maker = TwoAxisMaker::for_livery("n642sp")
        .with_controls(vec![key])
        .with_lamps(lamps.iter().map(|id| lamp(id)).collect());
    flight.equip(vec![Rc::new(maker)]).unwrap();
    flight.select_livery("c172s", "n642sp").unwrap();
    flight.restart().unwrap();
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

#[test]
fn every_lamp_of_the_glass_tail_is_a_part_that_glows() {
    let flight = in_the_glass_tail(&N642SP);
    assert_eq!(flight.unplaced_lamps(), Vec::<String>::new());
    let mut names = flight.lamp_names().to_vec();
    names.sort_unstable();
    assert_eq!(names, N642SP);

    let model = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp).unwrap();
    let parts = model.parts().iter();
    let of_the_model = parts.filter(|part| part.role == PartRole::PanelLamp);
    let of_the_model: Vec<_> = of_the_model
        .inspect(|part| {
            let glow = part.material.emissive_rgb.into_iter().fold(0.0, f32::max);
            assert!(glow > 0.5, "{}: {glow}", part.prim_path);
        })
        .map(|part| part.prim_path.as_str())
        .collect();
    assert_eq!(of_the_model.len(), N642SP.len());
    for prim in flight.lit_lamps().prims {
        assert!(of_the_model.contains(&prim.as_str()), "{prim}");
    }
}

#[test]
fn the_glass_tail_shows_the_lamps_of_the_set_aboard_and_no_others() {
    let all = N642SP.len();
    let shares: Vec<_> = (1..=all).map(|nth| nth as f64 / all as f64).collect();
    // A set with all of them, and one that lacks some of either unit.
    for has in [N642SP.to_vec(), N642SP[5..25].to_vec()] {
        let mut flight = in_the_glass_tail(&has);
        let lit: Vec<_> = shares
            .iter()
            .map(|share| LampLight::white(*share))
            .collect();
        light(&mut flight, &lit[..has.len()]);
        let now = |flight: &Flight| {
            let names = flight.lamp_names().iter().cloned();
            names.zip(flight.lit_lamps().light).collect::<Vec<_>>()
        };
        let lamps = now(&flight);
        assert_eq!(lamps.len(), N642SP.len());
        for (name, light) in lamps {
            let share = has.iter().position(|lamp| *lamp == name);
            let share = share.map_or(0.0, |nth| shares[nth] as f32);
            assert_eq!(light, [share; 3], "{name}");
        }
        flight.switch_avionics_off();
        let lamps = now(&flight);
        assert_eq!(lamps.len(), N642SP.len());
        assert!(lamps.iter().all(|(_, light)| *light == DARK), "{lamps:?}");
    }
}

/// Other avionics come aboard with another livery in flight, and these have nothing to work.
#[test]
fn lamps_that_come_aboard_in_flight_without_a_key_are_found() {
    let mut flight = Flight::new().unwrap();
    let lamps = N642SP.map(lamp).to_vec();
    let maker = TwoAxisMaker::for_livery("n642sp").with_lamps(lamps);
    flight.equip(vec![Rc::new(maker)]).unwrap();
    flight.select_livery("c172s", "n172sp").unwrap();
    flight.restart().unwrap();
    wait(&mut flight, 0.5);
    assert!(flight.avionics().is_none());

    flight.select_livery("c172s", "n642sp").unwrap();
    wait(&mut flight, 0.5);
    light(&mut flight, &[LampLight::white(1.0); N642SP.len()]);
    let lit = flight.lit_lamps().light;
    assert_eq!(lit, [WHITE; N642SP.len()]);
}
