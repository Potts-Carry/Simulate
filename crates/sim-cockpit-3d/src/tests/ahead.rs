use sim_aircraft_systems::{Cockpit, ControlKind, Guard, GuardKind, Keeps, Panel, Travel};
use sim_core::{ControlWork, CrewAction, SimInstant, TickSpan};

use super::{ctrl, det, detents_2, range_of, ray_to};
use crate::{CockpitScene, PointerEvent, PointerSession, PoseBuffer};

fn works(actions: &[CrewAction]) -> Vec<ControlWork> {
    actions
        .iter()
        .map(|a| match *a {
            CrewAction::WorkControl { work, .. } => work,
            other => panic!("unexpected action {other:?}"),
        })
        .collect()
}

fn ahead_cockpit() -> Cockpit {
    let rotary = Travel::Detents {
        places: vec![
            det("OFF", false),
            det("LOW", false),
            det("MED", false),
            det("HIGH", false),
        ],
        rest: 0,
    };
    Cockpit {
        panels: vec![Panel {
            id: "ahead".to_owned(),
            title: "Ahead".to_owned(),
            controls: vec![
                ctrl(
                    "knob.a",
                    ControlKind::Knob,
                    range_of(0.0, 100.0, "pct", Vec::new()),
                    None,
                ),
                ctrl("rot.a", ControlKind::Rotary, rotary, None),
                ctrl(
                    "btn.a",
                    ControlKind::Button,
                    detents_2("OFF", "PUSH", true, 0),
                    None,
                ),
                ctrl(
                    "sw.pull",
                    ControlKind::Toggle,
                    detents_2("OFF", "ON", false, 0),
                    Some(Guard {
                        kind: GuardKind::Pull,
                        keeps: Keeps::Every,
                        shuts_to_rest: false,
                    }),
                ),
            ],
            indicators: Vec::new(),
        }],
    }
}

fn ahead_manifest() -> &'static str {
    r#"{"schema_version":1,"controls":[
      {"id":"knob.a","prims":{"moving":["/R/Knob"],"follow":[]},"touch":[{"prims":["/R/Knob"],"centre":[0.0,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.02,0.02,0.02]}],"motion":[{"type":"turn","origin":[0.0,1.0,0.0],"axis":[0,1,0],"travel":{"least":0.0,"most":3.0}}]},
      {"id":"rot.a","prims":{"moving":["/R/Rot"],"follow":[]},"touch":[{"prims":["/R/Rot"],"centre":[0.2,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.02,0.02,0.02]}],"motion":[{"type":"turn","origin":[0.2,1.0,0.0],"axis":[0,1,0],"travel":{"OFF":0.0,"LOW":0.5,"MED":1.0,"HIGH":1.5}}]},
      {"id":"btn.a","prims":{"moving":["/R/Btn"],"follow":[]},"touch":[{"prims":["/R/Btn"],"centre":[0.4,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.015,0.015]}],"motion":[{"type":"slide","origin":[0.4,1.0,0.0],"axis":[0,1,0],"travel":{"OFF":0.0,"PUSH":0.005}}]},
      {"id":"sw.pull","prims":{"moving":["/R/Pull"],"follow":[]},"touch":[{"prims":["/R/Pull"],"centre":[0.6,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.015,0.015]}],"motion":[{"type":"turn","origin":[0.6,1.01,0.0],"axis":[1,0,0],"travel":{"OFF":0.0,"ON":0.5}}],"guard":{"kind":"pull","prims":["/R/Pull"],"motion":{"type":"slide","origin":[0.6,1.0,0.0],"axis":[0,-1,0],"travel":{"latched":0.0,"pulled":0.01}},"touch":{"prims":["/R/Pull"],"centre":[0.6,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.015,0.015]}}}
    ]}"#
}

#[test]
fn ten_small_drags_in_one_instant_equal_one_large_drag() {
    let cockpit = ahead_cockpit();
    let scene = CockpitScene::from_json(ahead_manifest(), &cockpit).unwrap();
    let pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    scene.evaluate(&pos, &Default::default(), &mut poses);
    let t0 = SimInstant::START;
    let knob = cockpit.find("knob.a").unwrap();
    let ray = ray_to(0.0, 1.0, 0.0);

    let mut small = PointerSession::default();
    small.handle(
        PointerEvent::Press { hand: 0, ray },
        t0,
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    let mut last_small = None;
    for _ in 0..10 {
        let a = small.handle(
            PointerEvent::Drag {
                hand: 0,
                delta_px: [8.0, 0.0],
            },
            t0,
            &cockpit,
            &scene,
            &pos,
            &poses,
        );
        last_small = works(&a).last().copied();
    }
    let mut big = PointerSession::default();
    big.handle(
        PointerEvent::Press { hand: 0, ray },
        t0,
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    let big_out = works(&big.handle(
        PointerEvent::Drag {
            hand: 0,
            delta_px: [80.0, 0.0],
        },
        t0,
        &cockpit,
        &scene,
        &pos,
        &poses,
    ));
    assert_eq!(last_small, Some(ControlWork::To(50.0)));
    assert_eq!(big_out, [ControlWork::To(50.0)]);
    assert_eq!(small.shown(&pos, t0).value(knob), Some(50.0));
    assert_eq!(pos.value(knob), Some(0.0));

    // Foreseen positions drive the rendered pose while the instant is held.
    let prim = scene.prim_index("/R/Knob").unwrap();
    scene.evaluate(small.shown(&pos, t0), &Default::default(), &mut poses);
    let m = poses.prim_transform(prim).unwrap();
    let angle = m.z_axis.x.atan2(m.z_axis.z);
    assert!((angle - 1.5).abs() < 1e-9, "got {angle}");
}

#[test]
fn aircraft_refusal_at_next_instant_still_reanchors() {
    let cockpit = ahead_cockpit();
    let scene = CockpitScene::from_json(ahead_manifest(), &cockpit).unwrap();
    let pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    scene.evaluate(&pos, &Default::default(), &mut poses);
    let t0 = SimInstant::START;
    let t1 = t0.advanced(TickSpan::from_ticks(1));
    let knob = cockpit.find("knob.a").unwrap();
    let mut session = PointerSession::default();

    session.handle(
        PointerEvent::Press {
            hand: 0,
            ray: ray_to(0.0, 1.0, 0.0),
        },
        t0,
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    let first = session.handle(
        PointerEvent::Drag {
            hand: 0,
            delta_px: [40.0, 0.0],
        },
        t0,
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert_eq!(works(&first), [ControlWork::To(25.0)]);
    assert_eq!(session.shown(&pos, t0).value(knob), Some(25.0));

    // Instant advances with `pos` still 0.0 (aircraft refused the move).
    assert_eq!(session.shown(&pos, t1).value(knob), Some(0.0));
    let second = session.handle(
        PointerEvent::Drag {
            hand: 0,
            delta_px: [16.0, 0.0],
        },
        t1,
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert_eq!(works(&second), [ControlWork::To(10.0)]);
    assert_eq!(session.shown(&pos, t1).value(knob), Some(10.0));
}

#[test]
fn press_and_release_in_one_instant() {
    let cockpit = ahead_cockpit();
    let scene = CockpitScene::from_json(ahead_manifest(), &cockpit).unwrap();
    let pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    scene.evaluate(&pos, &Default::default(), &mut poses);
    let t0 = SimInstant::START;
    let mut session = PointerSession::default();
    let mut send = |ev| works(&session.handle(ev, t0, &cockpit, &scene, &pos, &poses));

    // Momentary button press + release in one instant; duplicate press sees prior release.
    let btn_ray = ray_to(0.4, 1.0, 0.0);
    let btn = cockpit.find("btn.a").unwrap();
    assert_eq!(
        send(PointerEvent::Press {
            hand: 0,
            ray: btn_ray
        }),
        [ControlWork::ToDetent(1)]
    );
    assert_eq!(
        send(PointerEvent::Press {
            hand: 0,
            ray: btn_ray
        }),
        [ControlWork::Release, ControlWork::ToDetent(1)]
    );
    assert_eq!(
        send(PointerEvent::Release { hand: 0 }),
        [ControlWork::Release]
    );

    // Two clicks on a 4-place rotary in one instant step 0 -> 1 -> 2.
    let rot_ray = ray_to(0.21, 1.0, 0.0);
    let rot = cockpit.find("rot.a").unwrap();
    for expected in [1_u8, 2] {
        send(PointerEvent::Press {
            hand: 0,
            ray: rot_ray,
        });
        assert_eq!(
            send(PointerEvent::Release { hand: 0 }),
            [ControlWork::ToDetent(expected)]
        );
    }
    assert_eq!(session.shown(&pos, t0).detent(btn), Some(0));
    assert_eq!(session.shown(&pos, t0).detent(rot), Some(2));
}

#[test]
fn guard_and_control_in_one_instant() {
    let cockpit = ahead_cockpit();
    let scene = CockpitScene::from_json(ahead_manifest(), &cockpit).unwrap();
    let pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    scene.evaluate(&pos, &Default::default(), &mut poses);
    let t0 = SimInstant::START;
    let mut session = PointerSession::default();
    let mut send = |ev| works(&session.handle(ev, t0, &cockpit, &scene, &pos, &poses));

    let pull_ray = ray_to(0.6, 1.0, 0.0);
    let pull = cockpit.find("sw.pull").unwrap();
    assert_eq!(
        send(PointerEvent::GuardPress {
            hand: 0,
            ray: pull_ray
        }),
        [ControlWork::Guard { open: true }]
    );
    assert!(send(PointerEvent::Release { hand: 0 }).is_empty());
    assert!(
        send(PointerEvent::Press {
            hand: 0,
            ray: pull_ray
        })
        .is_empty()
    );
    assert_eq!(
        send(PointerEvent::Release { hand: 0 }),
        [ControlWork::ToDetent(1), ControlWork::Release]
    );
    assert_eq!(session.shown(&pos, t0).detent(pull), Some(1));
    assert!(!session.shown(&pos, t0).standing(pull).unwrap().guard_open);
}

#[test]
fn two_wheel_events_in_one_instant() {
    let cockpit = ahead_cockpit();
    let scene = CockpitScene::from_json(ahead_manifest(), &cockpit).unwrap();
    let pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    scene.evaluate(&pos, &Default::default(), &mut poses);
    let t0 = SimInstant::START;
    let mut session = PointerSession::default();

    let knob = cockpit.find("knob.a").unwrap();
    for expected in [5.0_f64, 10.0] {
        let a = session.handle(
            PointerEvent::Wheel {
                ray: ray_to(0.0, 1.0, 0.0),
                steps: 1,
            },
            t0,
            &cockpit,
            &scene,
            &pos,
            &poses,
        );
        assert_eq!(works(&a), [ControlWork::To(expected)]);
    }
    assert_eq!(session.shown(&pos, t0).value(knob), Some(10.0));

    let rot = cockpit.find("rot.a").unwrap();
    for expected in [1_u8, 2] {
        let a = session.handle(
            PointerEvent::Wheel {
                ray: ray_to(0.2, 1.0, 0.0),
                steps: 1,
            },
            t0,
            &cockpit,
            &scene,
            &pos,
            &poses,
        );
        assert_eq!(works(&a), [ControlWork::ToDetent(expected)]);
    }
    assert_eq!(session.shown(&pos, t0).detent(rot), Some(2));
}
