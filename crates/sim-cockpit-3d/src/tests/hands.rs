use sim_aircraft_systems::{Cockpit, ControlKind, Panel, Positions, Travel};
use sim_core::{ControlWork, CrewAction};

use super::{apply_all, ctrl, det, detents_2, mark, range_of, ray_to};
use crate::{CockpitScene, PointerEvent, PointerSession, PoseBuffer, Ray};

fn works(actions: &[CrewAction]) -> Vec<ControlWork> {
    actions
        .iter()
        .map(|a| match *a {
            CrewAction::WorkControl { work, .. } => work,
            other => panic!("unexpected action {other:?}"),
        })
        .collect()
}

fn hands_cockpit() -> Cockpit {
    let lev = range_of(
        0.0,
        100.0,
        "pct",
        vec![
            mark("IDLE", 0.0, 2.0),
            mark("MID", 50.0, 2.0),
            mark("MAX", 100.0, 2.0),
        ],
    );
    let knob = range_of(0.0, 100.0, "pct", vec![mark("HALF", 50.0, 2.0)]);
    let wheel = range_of(-10.0, 10.0, "deg", vec![mark("ZERO", 0.0, 0.5)]);
    let rotary = Travel::Detents {
        places: vec![
            det("OFF", false),
            det("LOW", false),
            det("MED", false),
            det("HIGH", false),
        ],
        rest: 0,
    };
    let toggle_mom = Travel::Detents {
        places: vec![det("DN", true), det("OFF", false), det("UP", true)],
        rest: 1,
    };
    let slide_det = Travel::Detents {
        places: vec![det("A", false), det("B", false), det("C", false)],
        rest: 0,
    };
    let btn_latch = Travel::Detents {
        places: vec![det("OFF", false), det("LOW", false), det("HIGH", false)],
        rest: 0,
    };
    Cockpit {
        panels: vec![Panel {
            id: "hands".to_owned(),
            title: "Hands".to_owned(),
            controls: vec![
                ctrl("lev.r", ControlKind::Lever, lev, None),
                ctrl("knob.r", ControlKind::Knob, knob, None),
                ctrl("wheel.r", ControlKind::Wheel, wheel, None),
                ctrl("rot.4", ControlKind::Rotary, rotary, None),
                ctrl("tog.mom", ControlKind::Toggle, toggle_mom, None),
                ctrl("sld.3", ControlKind::Lever, slide_det, None),
                ctrl(
                    "btn.m",
                    ControlKind::Button,
                    detents_2("OFF", "PUSH", true, 0),
                    None,
                ),
                ctrl("btn.l", ControlKind::Button, btn_latch, None),
                ctrl(
                    "cb.f",
                    ControlKind::Breaker,
                    detents_2("IN", "OUT", false, 0),
                    None,
                ),
            ],
            indicators: Vec::new(),
        }],
    }
}

fn hands_manifest() -> &'static str {
    r#"{"schema_version":1,"controls":[
      {"id":"lev.r","prims":{"moving":["/R/Lev"],"follow":[]},
       "touch":[{"prims":["/R/Lev"],"centre":[0.0,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.02,0.02,0.04]}],
       "motion":[{"type":"slide","origin":[0.0,1.0,0.0],"axis":[0,0,1],"travel":{"least":0.0,"most":0.1}}]},
      {"id":"knob.r","prims":{"moving":["/R/Knob"],"follow":[]},
       "touch":[{"prims":["/R/Knob"],"centre":[0.2,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.02,0.02,0.02]}],
       "motion":[{"type":"turn","origin":[0.2,1.0,0.0],"axis":[0,1,0],"travel":{"least":0.0,"most":3.0}}]},
      {"id":"wheel.r","prims":{"moving":["/R/Wheel"],"follow":[]},
       "touch":[{"prims":["/R/Wheel"],"centre":[0.4,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.02,0.02,0.02]}],
       "motion":[{"type":"turn","origin":[0.4,1.0,0.0],"axis":[1,0,0],"travel":{"least":-1.0,"most":1.0}}]},
      {"id":"rot.4","prims":{"moving":["/R/Rot"],"follow":[]},
       "touch":[{"prims":["/R/Rot"],"centre":[0.6,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.02,0.02,0.02]}],
       "motion":[{"type":"turn","origin":[0.6,1.0,0.0],"axis":[0,1,0],"travel":{"OFF":0.0,"LOW":0.5,"MED":1.0,"HIGH":1.5}}]},
      {"id":"tog.mom","prims":{"moving":["/R/Tog"],"follow":[]},
       "touch":[{"prims":["/R/Tog"],"centre":[0.8,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.02]}],
       "motion":[{"type":"turn","origin":[0.8,1.02,0.0],"axis":[1,0,0],"travel":{"DN":0.4,"OFF":0.0,"UP":-0.4}}]},
      {"id":"sld.3","prims":{"moving":["/R/Sld"],"follow":[]},
       "touch":[{"prims":["/R/Sld"],"centre":[1.0,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.015,0.03]}],
       "motion":[{"type":"slide","origin":[1.0,1.0,0.0],"axis":[0,0,1],"travel":{"A":0.0,"B":0.02,"C":0.04}}]},
      {"id":"btn.m","prims":{"moving":["/R/BtnM"],"follow":[]},
       "touch":[{"prims":["/R/BtnM"],"centre":[1.2,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],
       "motion":[{"type":"slide","origin":[1.2,1.0,0.0],"axis":[0,1,0],"travel":{"OFF":0.0,"PUSH":0.005}}]},
      {"id":"btn.l","prims":{"moving":["/R/BtnL"],"follow":[]},
       "touch":[{"prims":["/R/BtnL"],"centre":[1.4,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],
       "motion":[{"type":"slide","origin":[1.4,1.0,0.0],"axis":[0,1,0],"travel":{"OFF":0.0,"LOW":0.004,"HIGH":0.008}}]},
      {"id":"cb.f","prims":{"moving":["/R/Cb"],"follow":[]},
       "touch":[{"prims":["/R/Cb"],"centre":[1.6,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],
       "motion":[{"type":"slide","origin":[1.6,1.0,0.0],"axis":[0,-1,0],"travel":{"IN":0.0,"OUT":0.015}}]}
    ]}"#
}

#[test]
fn clicking_range_controls_does_not_move_them_while_drag_and_wheel_do() {
    let cockpit = hands_cockpit();
    let scene = CockpitScene::from_json(hands_manifest(), &cockpit).unwrap();
    let mut pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    let mut session = PointerSession::default();
    scene.evaluate(&pos, &mut poses);

    for (name, x) in [("lev.r", 0.0), ("knob.r", 0.2), ("wheel.r", 0.4)] {
        let id = cockpit.find(name).unwrap();
        let before = pos.value(id).unwrap();
        let press = session.handle(
            PointerEvent::Press {
                ray: ray_to(x, 1.0, 0.0),
            },
            &cockpit,
            &scene,
            &pos,
            &poses,
        );
        let rel = session.handle(PointerEvent::Release, &cockpit, &scene, &pos, &poses);
        assert!(press.is_empty(), "{name} press should not move");
        assert!(rel.is_empty(), "{name} click release should not move");
        assert_eq!(pos.value(id), Some(before));
    }

    // Wheel moves a range lever step-by-step (2 notches = 2 To actions).
    let lev = cockpit.find("lev.r").unwrap();
    let wheel_acts = session.handle(
        PointerEvent::Wheel {
            ray: ray_to(0.0, 1.0, 0.0),
            steps: 2,
        },
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert_eq!(
        works(&wheel_acts),
        [ControlWork::To(5.0), ControlWork::To(10.0)]
    );
    apply_all(&cockpit, &mut pos, &wheel_acts);
    assert_eq!(pos.value(lev), Some(10.0));

    // Wheel stops at an intermediate mark along the range.
    cockpit.work(&mut pos, lev, ControlWork::To(47.0)).unwrap();
    let mark_acts = session.handle(
        PointerEvent::Wheel {
            ray: ray_to(0.0, 1.0, 0.0),
            steps: 2,
        },
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert_eq!(
        works(&mark_acts),
        [ControlWork::To(50.0), ControlWork::To(55.0)]
    );
}

fn click_at(
    session: &mut PointerSession,
    cockpit: &Cockpit,
    scene: &CockpitScene,
    pos: &Positions,
    poses: &PoseBuffer,
    ray: Ray,
) -> Vec<CrewAction> {
    let _ = session.handle(PointerEvent::Press { ray }, cockpit, scene, pos, poses);
    session.handle(PointerEvent::Release, cockpit, scene, pos, poses)
}

#[test]
fn detent_drag_and_wheel_emit_every_intermediate_place() {
    let cockpit = hands_cockpit();
    let scene = CockpitScene::from_json(hands_manifest(), &cockpit).unwrap();
    let mut pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    let mut session = PointerSession::default();
    scene.evaluate(&pos, &mut poses);

    let rot = cockpit.find("rot.4").unwrap();
    let ray = ray_to(0.6, 1.0, 0.0);
    let _ = session.handle(PointerEvent::Press { ray }, &cockpit, &scene, &pos, &poses);
    let drag_up = session.handle(
        PointerEvent::Drag {
            delta_px: [84.0, 0.0],
        },
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert_eq!(
        works(&drag_up),
        [
            ControlWork::ToDetent(1),
            ControlWork::ToDetent(2),
            ControlWork::ToDetent(3),
        ]
    );
    apply_all(&cockpit, &mut pos, &drag_up);

    let drag_down = session.handle(
        PointerEvent::Drag {
            delta_px: [-84.0, 0.0],
        },
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert_eq!(
        works(&drag_down),
        [
            ControlWork::ToDetent(2),
            ControlWork::ToDetent(1),
            ControlWork::ToDetent(0),
        ]
    );
    apply_all(&cockpit, &mut pos, &drag_down);
    let _ = session.handle(PointerEvent::Release, &cockpit, &scene, &pos, &poses);

    let wheel_up = session.handle(
        PointerEvent::Wheel { ray, steps: 3 },
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert_eq!(
        works(&wheel_up),
        [
            ControlWork::ToDetent(1),
            ControlWork::ToDetent(2),
            ControlWork::ToDetent(3),
        ]
    );
    apply_all(&cockpit, &mut pos, &wheel_up);
    assert_eq!(pos.detent(rot), Some(3));
}

#[test]
fn side_click_steps_one_place_and_stops_without_wrapping() {
    let cockpit = hands_cockpit();
    let scene = CockpitScene::from_json(hands_manifest(), &cockpit).unwrap();
    let mut pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    let mut session = PointerSession::default();

    let rot = cockpit.find("rot.4").unwrap();
    scene.evaluate(&pos, &mut poses);
    assert!(
        click_at(
            &mut session,
            &cockpit,
            &scene,
            &pos,
            &poses,
            ray_to(0.59, 1.0, 0.0)
        )
        .is_empty()
    );

    for expected in [1_u8, 2, 3] {
        scene.evaluate(&pos, &mut poses);
        let rel = click_at(
            &mut session,
            &cockpit,
            &scene,
            &pos,
            &poses,
            ray_to(0.61, 1.0, 0.0),
        );
        assert_eq!(works(&rel), [ControlWork::ToDetent(expected)]);
        apply_all(&cockpit, &mut pos, &rel);
    }

    scene.evaluate(&pos, &mut poses);
    assert!(
        click_at(
            &mut session,
            &cockpit,
            &scene,
            &pos,
            &poses,
            ray_to(0.61, 1.0, 0.0)
        )
        .is_empty()
    );
    assert_eq!(pos.detent(rot), Some(3));

    let sld = cockpit.find("sld.3").unwrap();
    scene.evaluate(&pos, &mut poses);
    let rel = click_at(
        &mut session,
        &cockpit,
        &scene,
        &pos,
        &poses,
        ray_to(1.0, 1.0, 0.02),
    );
    assert_eq!(works(&rel), [ControlWork::ToDetent(1)]);
    apply_all(&cockpit, &mut pos, &rel);
    assert_eq!(pos.detent(sld), Some(1));
}

#[test]
fn buttons_push_hold_and_release_matching_flat_page() {
    let cockpit = hands_cockpit();
    let scene = CockpitScene::from_json(hands_manifest(), &cockpit).unwrap();
    let mut pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    let mut session = PointerSession::default();
    scene.evaluate(&pos, &mut poses);

    let bm = cockpit.find("btn.m").unwrap();
    let p = session.handle(
        PointerEvent::Press {
            ray: ray_to(1.2, 1.0, 0.0),
        },
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert_eq!(works(&p), [ControlWork::ToDetent(1)]);
    apply_all(&cockpit, &mut pos, &p);
    assert_eq!(pos.detent(bm), Some(1));
    let r = session.handle(PointerEvent::Release, &cockpit, &scene, &pos, &poses);
    assert_eq!(works(&r), [ControlWork::Release]);
    apply_all(&cockpit, &mut pos, &r);
    assert_eq!(pos.detent(bm), Some(0));

    let bl = cockpit.find("btn.l").unwrap();
    for expected in [1_u8, 2, 0] {
        let p = session.handle(
            PointerEvent::Press {
                ray: ray_to(1.4, 1.0, 0.0),
            },
            &cockpit,
            &scene,
            &pos,
            &poses,
        );
        assert_eq!(works(&p), [ControlWork::ToDetent(expected)]);
        apply_all(&cockpit, &mut pos, &p);
        assert!(
            session
                .handle(PointerEvent::Release, &cockpit, &scene, &pos, &poses)
                .is_empty()
        );
        assert_eq!(pos.detent(bl), Some(expected));
    }
}

#[test]
fn momentary_toggle_and_breaker_match_flat_page_rules() {
    let cockpit = hands_cockpit();
    let scene = CockpitScene::from_json(hands_manifest(), &cockpit).unwrap();
    let mut pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    let mut session = PointerSession::default();
    scene.evaluate(&pos, &mut poses);

    // 3-place momentary toggle: upper side (UP = -0.4 about +X) holds UP and springs back.
    let tog = cockpit.find("tog.mom").unwrap();
    let p = session.handle(
        PointerEvent::Press {
            ray: ray_to(0.8, 1.0, 0.015),
        },
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert_eq!(works(&p), [ControlWork::ToDetent(2)]);
    apply_all(&cockpit, &mut pos, &p);
    assert_eq!(pos.detent(tog), Some(2));
    let r = session.handle(PointerEvent::Release, &cockpit, &scene, &pos, &poses);
    assert_eq!(works(&r), [ControlWork::Release]);
    apply_all(&cockpit, &mut pos, &r);
    assert_eq!(pos.detent(tog), Some(1));

    // Breaker flips IN -> OUT -> IN regardless of hit side.
    let cb = cockpit.find("cb.f").unwrap();
    for (z, expected) in [(0.008, 1_u8), (-0.008, 0)] {
        let r = click_at(
            &mut session,
            &cockpit,
            &scene,
            &pos,
            &poses,
            ray_to(1.6, 1.0, z),
        );
        assert_eq!(works(&r), [ControlWork::ToDetent(expected)]);
        apply_all(&cockpit, &mut pos, &r);
        assert_eq!(pos.detent(cb), Some(expected));
    }
}
