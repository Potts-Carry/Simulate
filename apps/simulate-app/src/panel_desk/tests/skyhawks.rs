//! The two 172S of the package: one with a glass panel, whose screens the avionics light and
//! whose keys and knobs work them, and one with round dials.

use std::collections::BTreeSet;

use serde_json::Value;
use sim_cockpit_3d::{CONTROLS_ASSET_PATH, PoseBuffer};

use super::cockpit_screens::{WINDOW, draw, head_down, look_down, seated_with};
use super::*;

/// The screens of the glass panel, each with the pixels of its picture.
const SCREENS: [(&str, [u32; 2]); 5] = [
    ("main_display", [1280, 768]),
    ("navigator", [600, 287]),
    ("second_radio", [480, 127]),
    ("standby_display", [640, 478]),
    ("transponder", [600, 124]),
];
/// How far down the pilot looks to have the whole panel in the window.
const AT_THE_PANEL_DEG: f64 = 20.0;

/// The entries that the package has for the controls of the 172S and of avionics.
fn places_for_controls() -> Vec<Value> {
    let package = sim_pack::builtin_c172s_package().unwrap();
    let places = package.asset(CONTROLS_ASSET_PATH).unwrap();
    let places: Value = serde_json::from_slice(places).unwrap();
    places["controls"].as_array().unwrap().clone()
}

/// Avionics that bring a key or a knob for every place that is for them.
fn controls_of(places: &[Value]) -> Vec<PanelControl> {
    let control = |place: &Value| {
        let (unit, name) = place["id"].as_str().unwrap().split_once('.').unwrap();
        match place["motion"][0]["travel"].get("step") {
            Some(_) => PanelControl::knob(unit, name, name),
            None => PanelControl::key(unit, name, name),
        }
    };
    let of_avionics = places.iter().filter(|place| place["avionics"] == true);
    of_avionics.map(control).collect()
}

/// The controls under the pixels of the window, for a pilot who looks at the panel.
fn under_the_pixels(bench: &Bench) -> BTreeSet<String> {
    let look = head_down(AT_THE_PANEL_DEG);
    let scene = bench.flight.cockpit_3d_scene().unwrap();
    let (cockpit, positions) = bench.flight.cockpit_3d_state().unwrap();
    let mut poses = PoseBuffer::default();
    scene.evaluate(&positions, &mut poses);
    let [wide, high] = WINDOW;
    let pixels = (0..high).flat_map(|y| (0..wide).map(move |x| [x, y]));
    let found = pixels.filter_map(|at| {
        let ray = bench.flight.cockpit_ray(&look, at.map(f64::from), WINDOW)?;
        let hit = scene.pick(ray, &positions, &poses)?;
        Some(cockpit.control(hit.control)?.id.clone())
    });
    found.collect()
}

#[test]
fn the_pilot_of_the_glass_tail_sees_every_screen_and_reaches_every_control() {
    let places = places_for_controls();
    let equipment = Equipment::default();
    let Some((mut bench, deck)) = seated_with("c172s", equipment, controls_of(&places)) else {
        return;
    };
    // A frame tells what was in view in the one before it.
    look_down(&mut bench, AT_THE_PANEL_DEG);
    look_down(&mut bench, AT_THE_PANEL_DEG);
    let seen = deck.borrow().places.clone();
    let mut screens: Vec<_> = seen.iter().map(|p| (p.name.as_str(), p.size_px)).collect();
    screens.sort_unstable();
    assert_eq!(screens, SCREENS);
    assert!(seen.iter().all(|place| place.in_view), "{seen:?}");

    assert_eq!(bench.flight.unplaced_controls(), Vec::<String>::new());
    // The knob that is pushed stands for the switch behind it.
    let pushed = places.iter().filter_map(|place| place["push"].as_str());
    let mut reached: BTreeSet<String> = pushed.map(str::to_owned).collect();
    reached.append(&mut under_the_pixels(&bench));
    let all = places
        .iter()
        .map(|place| place["id"].as_str().unwrap().to_owned());
    assert_eq!(reached, all.collect());
}

#[test]
fn the_tail_with_round_dials_has_no_screens_and_the_avionics_go_on() {
    let controls = controls_of(&places_for_controls());
    let Some((mut bench, deck)) = seated_with("c172s", Equipment::default(), controls) else {
        return;
    };
    assert_eq!(deck.borrow().places.len(), SCREENS.len());
    bench.wear("n172sp").unwrap();
    draw(&mut bench, 3);
    let maps = bench.screen.as_ref().unwrap().rig.maps().unwrap();
    assert!(maps.screen_places().is_empty());
    assert!(!maps.reads_cockpit_screens());
    let set = bench.avionics().map(|set| TwoAxis::of(set).state.steps);
    assert!(set.is_some_and(|steps| steps > 0));
}
