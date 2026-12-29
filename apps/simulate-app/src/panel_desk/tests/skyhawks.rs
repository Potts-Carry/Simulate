//! The two 172S of the package: one with a glass panel, whose screens the avionics light and
//! whose keys and knobs work them, and one with round dials.

use std::collections::BTreeSet;

use serde_json::Value;
use sim_cockpit_3d::{CONTROLS_ASSET_PATH, PoseBuffer};

use super::cockpit_screens::{WINDOW, draw, head_down, look_down, point, seated_with};
use super::*;
use crate::avionics_panel::FingerPhase;

/// The screens of the glass panel, each with the pixels of its picture.
const SCREENS: [(&str, [u32; 2]); 5] = [
    ("main_display", [1280, 768]),
    ("navigator", [600, 287]),
    ("second_radio", [480, 127]),
    ("standby_display", [640, 478]),
    ("transponder", [600, 124]),
];
/// How far down the pilot looks to have the whole panel in the window.
pub(super) const AT_THE_PANEL_DEG: f64 = 20.0;
/// How far to the right they turn as well for what the edge of the window cuts off then.
const TO_THE_RIGHT_DEG: f64 = 10.0;

/// The entries that the package has for the controls of the 172S and of avionics.
pub(super) fn places_for_controls() -> Vec<Value> {
    listed("controls")
}

/// The entries of a `list` of the package's cockpit.
pub(super) fn listed(list: &str) -> Vec<Value> {
    let package = sim_pack::builtin_c172s_package().unwrap();
    let places = package.asset(CONTROLS_ASSET_PATH).unwrap();
    let places: Value = serde_json::from_slice(places).unwrap();
    places[list].as_array().unwrap().clone()
}

/// Avionics that bring a key or a knob for every place that is for them.
pub(super) fn controls_of(places: &[Value]) -> Vec<PanelControl> {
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

/// The controls under the pixels of the window, for a pilot who looks at the panel and
/// `right_deg` to the right.
fn under_the_pixels(bench: &Bench, right_deg: f64) -> BTreeSet<String> {
    let found = controls_by_pixel(bench, right_deg);
    found.into_iter().map(|(_, name)| name).collect()
}

/// The pixels of the window that show a control, each with its name.
pub(super) fn controls_by_pixel(bench: &Bench, right_deg: f64) -> Vec<([u32; 2], String)> {
    let mut look = head_down(AT_THE_PANEL_DEG);
    look.nudge(right_deg.to_radians(), 0.0);
    let scene = bench.flight.cockpit_3d_scene().unwrap();
    let (cockpit, positions) = bench.flight.cockpit_3d_state().unwrap();
    let mut poses = PoseBuffer::default();
    bench.flight.pose_cockpit(&positions, false, &mut poses);
    let [wide, high] = WINDOW;
    let pixels = (0..high).flat_map(|y| (0..wide).map(move |x| [x, y]));
    let found = pixels.filter_map(|at| {
        let ray = bench.flight.cockpit_ray(&look, at.map(f64::from), WINDOW)?;
        let hit = scene.pick(ray, &positions, &poses)?;
        Some((at, cockpit.control(hit.control)?.id.clone()))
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
    reached.append(&mut under_the_pixels(&bench, 0.0));
    let ids = places.iter().map(|place| place["id"].as_str().unwrap());
    let all: BTreeSet<String> = ids.map(str::to_owned).collect();
    // A metre ahead this window ends 0.736 m to the right, and the inner ring of the audio
    // panel's knob, which stands out towards the pilot, begins at 0.742 m.
    let beside: Vec<_> = all.difference(&reached).collect();
    assert_eq!(beside, ["audio_panel.audio_small"]);
    reached.append(&mut under_the_pixels(&bench, TO_THE_RIGHT_DEG));
    assert_eq!(reached, all);
}

/// With the column forward and the wheel turned so, a trim paddle stands before the main display.
#[test]
fn a_finger_on_a_switch_of_the_wheel_is_the_screens_behind_it_only_while_the_yoke_is_hidden() {
    let controls = controls_of(&places_for_controls());
    let Some((mut bench, deck)) = seated_with("c172s", Equipment::default(), controls) else {
        return;
    };
    let held = ControlInputs {
        pitch: -1.0,
        roll: 0.55,
        ..ControlInputs::default()
    };
    bench.look(0.0, -AT_THE_PANEL_DEG);
    draw(&mut bench, 3);
    bench.fly(0.1, 0.1, held).unwrap();
    let mut on_it = controls_by_pixel(&bench, 0.0);
    on_it.retain(|(_, name)| name == "yoke.trim_down");
    assert!(!on_it.is_empty());
    let taken = |bench: &mut Bench, at: [u32; 2]| {
        let at = at.map(f64::from);
        let taken = point(bench, FingerPhase::Down, at);
        point(bench, FingerPhase::Up, at);
        taken
    };
    let through = on_it.iter().filter(|(at, _)| taken(&mut bench, *at));
    assert_eq!(through.count(), 0);
    assert_eq!(deck.borrow().touches, []);
    let rig = |bench: &mut Bench, hidden| {
        let rig = &mut bench.screen.as_mut().unwrap().rig;
        rig.set_hide_cockpit_controls(hidden);
    };
    rig(&mut bench, true);
    let through = on_it.iter().filter(|(at, _)| taken(&mut bench, *at));
    assert!(through.count() > 0);
    let touched = &deck.borrow().touches;
    assert!(touched.iter().all(|(screen, ..)| screen == "main_display"));
}

/// Avionics that are the main display and its mode controller alone.
#[test]
fn a_set_without_the_units_beside_it_leaves_their_keys_and_knobs_at_rest() {
    let places = places_for_controls();
    let is_brought = |place: &&Value| {
        let unit = place["id"].as_str().unwrap().split_once('.').unwrap().0;
        ["main_display", "mode_controller"].contains(&unit)
    };
    let brought: Vec<_> = places.iter().filter(is_brought).cloned().collect();
    let controls = controls_of(&brought);
    assert_eq!(controls.len(), 27);
    let Some((mut bench, _)) = seated_with("c172s", Equipment::default(), controls) else {
        return;
    };
    look_down(&mut bench, AT_THE_PANEL_DEG);
    assert_eq!(bench.flight.unplaced_controls(), Vec::<String>::new());
    let scene = bench.flight.cockpit_3d_scene().unwrap();
    let others = places.iter().filter(|place| place["avionics"] == true);
    let others = others.filter(|place| !is_brought(place));
    let others: Vec<_> = others.map(|place| place["id"].as_str().unwrap()).collect();
    assert_eq!(scene.left_out(), others);
    let paths = scene.prim_paths();
    for unit in [
        "StandbyDisplay",
        "Navigator",
        "SecondRadio",
        "Transponder",
        "AudioPanel",
    ] {
        let of_unit = format!("/Avionics/{unit}/");
        assert!(!paths.iter().any(|path| path.contains(&of_unit)), "{unit}");
    }
    let mut found = under_the_pixels(&bench, 0.0);
    found.retain(|name| !name.starts_with("elec."));
    let pushed = brought.iter().filter_map(|place| place["push"].as_str());
    found.extend(pushed.map(str::to_owned));
    let ids = brought.iter().map(|place| place["id"].as_str().unwrap());
    assert_eq!(found, ids.map(str::to_owned).collect());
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
