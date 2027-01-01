//! Buttons on a wheel that the flight controls move and that is no control itself.

use glam::DVec3;
use sim_aircraft_systems::{Cockpit, ControlKind, Panel, Place, Positions};
use sim_core::{CockpitControls, ControlWork, SimInstant};

use super::{apply_all, ctrl, detents_2};
use crate::{Cockpit3dError, CockpitScene, PointerEvent, PointerSession, PoseBuffer, Ray};

const PULL_M: f64 = 0.07;
const TURN_RAD: f64 = 1.5;
const PRESS_M: f64 = 0.002;
const TALK: DVec3 = DVec3::new(0.1, 0.98, 0.0);
const WHEEL: &str = r#"{"id":"wheel","joints":[
  {"channel":"pitch","type":"slide","origin":[0,1,0],"axis":[0,-1,0],"travel":{"least":-0.07,"most":0.07}},
  {"channel":"roll","type":"turn","origin":[0,1,0],"axis":[0,1,0],"travel":{"least":-1.5,"most":1.5}}]}"#;

fn cockpit() -> Cockpit {
    cockpit_with(&["talk", "trim.up", "trim.down", "behind"])
}

fn cockpit_with(buttons: &[&str]) -> Cockpit {
    let button = |id| {
        let push = detents_2("out", "in", true, 0);
        ctrl(id, ControlKind::Button, push, None)
    };
    Cockpit {
        panels: vec![Panel {
            id: "main".to_owned(),
            title: "Main".to_owned(),
            controls: buttons.iter().copied().map(button).collect(),
            indicators: Vec::new(),
        }],
    }
}

/// One button at `centre`, `mounted` by its `carried_by`.
fn entry(id: &str, prims: &str, centre: [f64; 3], mounted: &str) -> String {
    format!(
        r#"{{"id":"{id}","prims":{{"moving":[{prims}]}},"carried_by":[{mounted}],
          "touch":[{{"centre":{centre:?},"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.005,0.009]}}],
          "motion":[{{"type":"slide","origin":{centre:?},"axis":[0,1,0],"travel":{{"out":0,"in":{PRESS_M}}}}}]}}"#
    )
}

/// Three buttons on a wheel, of which two press the same part, and one on the panel behind.
fn manifest(carriers: &str, down_on: &str) -> String {
    let controls = [
        entry("trim.down", r#""/R/Trim""#, [-0.1, 0.98, -0.01], down_on),
        entry("trim.up", r#""/R/Trim""#, [-0.1, 0.98, 0.01], r#""wheel""#),
        entry("talk", r#""/R/Talk""#, TALK.to_array(), r#""wheel""#),
        entry("behind", "", [0.1, 1.3, 0.0], ""),
    ];
    let controls = controls.join(",");
    format!(r#"{{"schema_version":1,"carriers":[{carriers}],"controls":[{controls}]}}"#)
}

fn scene(cockpit: &Cockpit) -> CockpitScene {
    CockpitScene::from_json(&manifest(WHEEL, r#""trim.up""#), cockpit).unwrap()
}

fn flown(pitch_norm: f64, roll_norm: f64) -> CockpitControls {
    CockpitControls {
        pitch_norm,
        roll_norm,
        ..CockpitControls::default()
    }
}

/// Where a point of the wheel is with the flight controls so far from neutral.
fn carried(at: DVec3, [pitch, roll]: [f64; 2]) -> DVec3 {
    let (sin, cos) = (roll * TURN_RAD).sin_cos();
    let right = at.x * cos + at.z * sin;
    let up = at.z * cos - at.x * sin;
    DVec3::new(right, at.y - pitch * PULL_M, up)
}

const PLACES: [[f64; 2]; 6] = [
    [0.0, 0.0],
    [1.0, 0.0],
    [-1.0, 0.0],
    [0.0, 1.0],
    [0.0, -1.0],
    [0.7, -0.4],
];

/// A line of sight straight ahead to `at`.
fn ahead(at: DVec3) -> Ray {
    Ray {
        origin: DVec3::new(at.x, 0.0, at.z),
        direction: DVec3::Y,
    }
}

/// A line of sight straight down to `at`, from below the other side of the wheel.
fn down(at: DVec3) -> Ray {
    Ray {
        origin: at + 0.05 * DVec3::Z,
        direction: DVec3::NEG_Z,
    }
}

#[test]
fn a_hand_finds_a_button_where_the_wheel_has_taken_it_and_holds_it_there() {
    let cockpit = cockpit();
    let scene = scene(&cockpit);
    let talk = cockpit.find("talk").unwrap();
    for (place, sight) in PLACES
        .into_iter()
        .flat_map(|p| [(p, ahead as fn(_) -> _), (p, down)])
    {
        let controls = flown(place[0], place[1]);
        let mut positions = cockpit.at_rest();
        let mut poses = PoseBuffer::default();
        scene.evaluate(&positions, &controls, &mut poses);
        let ray = sight(carried(TALK, place));
        let mut hand = PointerSession::default();
        let now = SimInstant::START;
        for (event, stands) in [
            (PointerEvent::Press { hand: 0, ray }, 1),
            (PointerEvent::Release { hand: 0 }, 0),
        ] {
            let actions = hand.handle(event, now, &cockpit, &scene, &positions, &poses);
            apply_all(&cockpit, &mut positions, &actions);
            let at = positions.standing(talk).unwrap().at;
            assert_eq!(at, Place::Detent(stands), "{place:?}");
        }
        // Nothing stays where the wheel no longer has it.
        if place[1] != 0.0 {
            let hit = scene.pick(ahead(TALK), &positions, &poses).unwrap();
            assert_eq!(cockpit.find("behind"), Some(hit.control), "{place:?}");
        }
    }
}

#[test]
fn a_pressed_part_moves_with_the_wheel_and_with_the_press() {
    let cockpit = cockpit();
    let scene = scene(&cockpit);
    let drawn = |positions: &Positions, prim: &str, at: DVec3, place: [f64; 2]| {
        let mut poses = PoseBuffer::default();
        scene.evaluate(positions, &flown(place[0], place[1]), &mut poses);
        let prim = scene.prim_index(prim).unwrap();
        poses.prim_transform(prim).unwrap().transform_point3(at)
    };
    let trim = DVec3::new(-0.1, 0.98, 0.0);
    for place in PLACES {
        for (button, prim, at) in [
            ("talk", "/R/Talk", TALK),
            ("trim.up", "/R/Trim", trim),
            ("trim.down", "/R/Trim", trim),
        ] {
            let mut positions = cockpit.at_rest();
            let still = drawn(&positions, prim, at, place);
            assert!((still - carried(at, place)).length() < 1e-12, "{place:?}");
            let button_id = cockpit.find(button).unwrap();
            let press = ControlWork::ToDetent(1);
            cockpit.work(&mut positions, button_id, press).unwrap();
            let pressed = drawn(&positions, prim, at, place);
            let went = pressed - still;
            let error = (went - DVec3::Y * PRESS_M).length();
            assert!(error < 1e-12, "{button} at {place:?}: {went}");
        }
    }
}

#[test]
fn a_part_named_with_what_it_carries_moves_a_control_once() {
    let cockpit = cockpit();
    for chain in [r#""trim.up","wheel""#, r#""wheel","trim.up""#] {
        let scene = CockpitScene::from_json(&manifest(WHEEL, chain), &cockpit).unwrap();
        let mut poses = PoseBuffer::default();
        scene.evaluate(&cockpit.at_rest(), &flown(1.0, 0.0), &mut poses);
        let prim = scene.prim_index("/R/Trim").unwrap();
        let went = poses.prim_transform(prim).unwrap().w_axis.truncate();
        assert!((went + DVec3::Y * PULL_M).length() < 1e-12, "{chain}");
    }
}

/// Avionics need not have every control of the manifest. What is mounted on one that they lack
/// is still on whatever carries that one.
#[test]
fn a_control_on_one_that_is_missing_stays_on_the_wheel() {
    let cockpit = cockpit_with(&["trim.down", "behind"]);
    let mut manifest = manifest(WHEEL, r#""trim.up""#);
    for missing in [r#""id":"trim.up""#, r#""id":"talk""#] {
        manifest = manifest.replace(missing, &format!(r#"{missing},"avionics":true"#));
    }
    let scene = CockpitScene::from_json(&manifest, &cockpit).unwrap();
    assert_eq!(scene.left_out(), ["trim.up", "talk"]);
    // What nobody presses is drawn by the joints of its own.
    assert_eq!(scene.prim_index("/R/Talk"), None);
    let trim = DVec3::new(-0.1, 0.98, -0.01);
    let positions = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    for place in PLACES {
        scene.evaluate(&positions, &flown(place[0], place[1]), &mut poses);
        let hit = scene.pick(ahead(carried(trim, place)), &positions, &poses);
        let hit = hit.map(|hit| hit.control);
        assert_eq!(hit, cockpit.find("trim.down"), "{place:?}");
        let prim = scene.prim_index("/R/Trim").unwrap();
        let drawn = poses.prim_transform(prim).unwrap().transform_point3(trim);
        assert!((drawn - carried(trim, place)).length() < 1e-12, "{place:?}");
    }
}

#[test]
fn behind_a_wheel_taken_out_of_view_a_hand_finds_the_panel() {
    let cockpit = cockpit();
    let scene = scene(&cockpit);
    let positions = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    scene.evaluate(&positions, &flown(0.0, 0.0), &mut poses);
    let trim = DVec3::new(-0.1, 0.98, -0.01);
    let found = |poses: &PoseBuffer, at| {
        let hit = scene.pick(ahead(at), &positions, poses)?;
        Some(cockpit.control(hit.control)?.id.clone())
    };
    let shown = [Some("talk".to_owned()), Some("trim.down".to_owned())];
    assert_eq!([TALK, trim].map(|at| found(&poses, at)), shown);
    poses.hide_flight_controls(true);
    // One is mounted on the wheel, the other on a control that is.
    let hidden = [Some("behind".to_owned()), None];
    assert_eq!([TALK, trim].map(|at| found(&poses, at)), hidden);
    scene.evaluate(&positions, &flown(0.0, 0.0), &mut poses);
    assert_eq!([TALK, trim].map(|at| found(&poses, at)), hidden);
    poses.hide_flight_controls(false);
    assert_eq!([TALK, trim].map(|at| found(&poses, at)), shown);
}

#[test]
fn a_carrier_that_follows_nothing_or_is_named_twice_is_refused() {
    let cockpit = cockpit();
    let refused = |carriers: &str, on: &str| {
        CockpitScene::from_json(&manifest(carriers, on), &cockpit).unwrap_err()
    };
    let on = r#""wheel""#;
    let yaw = WHEEL.replace("roll", "yaw");
    assert!(matches!(
        refused(&yaw, on),
        Cockpit3dError::UnknownChannel { carrier, channel } if carrier == "wheel" && channel == "yaw"
    ));
    let open = WHEEL.replace(r#""least":-1.5,"#, "");
    assert!(matches!(
        refused(&open, on),
        Cockpit3dError::MissingTravel { control, .. } if control == "wheel"
    ));
    for twice in [
        format!("{WHEEL},{WHEEL}"),
        WHEEL.replace(r#""wheel""#, r#""talk""#) + "," + WHEEL,
    ] {
        let error = refused(&twice, on);
        assert!(matches!(error, Cockpit3dError::DuplicateControl(_)));
    }
    assert!(matches!(
        refused(WHEEL, r#""stick""#),
        Cockpit3dError::UnknownCarrier { carrier, .. } if carrier == "stick"
    ));
}
