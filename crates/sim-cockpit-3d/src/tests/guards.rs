use sim_aircraft_systems::{
    Cockpit, ControlKind, Guard, GuardKind, Keeps, Panel, Place, Positions, Travel,
};
use sim_core::{ControlWork, CrewAction, SimInstant, TickSpan};

use super::{apply_all, ctrl, det, detents_2, mark, range_of, ray_to};
use crate::{CockpitScene, PointerEvent, PointerSession, PoseBuffer, Ray};

struct Rig {
    cockpit: Cockpit,
    scene: CockpitScene,
    pos: Positions,
    poses: PoseBuffer,
    session: PointerSession,
}

impl Rig {
    fn new() -> Self {
        let cockpit = guards_cockpit();
        let scene = CockpitScene::from_json(guards_manifest(), &cockpit).unwrap();
        let pos = cockpit.at_rest();
        let mut poses = PoseBuffer::default();
        scene.evaluate(&pos, &Default::default(), &mut poses);
        Self {
            cockpit,
            scene,
            pos,
            poses,
            session: PointerSession::default(),
        }
    }

    fn send(&mut self, ev: PointerEvent) -> Vec<ControlWork> {
        let actions = self.session.handle(
            ev,
            SimInstant::START,
            &self.cockpit,
            &self.scene,
            &self.pos,
            &self.poses,
        );
        apply_all(&self.cockpit, &mut self.pos, &actions);
        self.scene
            .evaluate(&self.pos, &Default::default(), &mut self.poses);
        works(&actions)
    }

    fn click(&mut self, hand: u64, ray: Ray, guard: bool) -> Vec<ControlWork> {
        let ev = if guard {
            PointerEvent::GuardPress { hand, ray }
        } else {
            PointerEvent::Press { hand, ray }
        };
        let mut out = self.send(ev);
        out.extend(self.send(PointerEvent::Release { hand }));
        out
    }
}

fn works(actions: &[CrewAction]) -> Vec<ControlWork> {
    actions
        .iter()
        .map(|a| match *a {
            CrewAction::WorkControl { work, .. } => work,
            other => panic!("unexpected action {other:?}"),
        })
        .collect()
}

fn guard_spec(kind: GuardKind, keeps: Keeps, shuts_to_rest: bool) -> Option<Guard> {
    Some(Guard {
        kind,
        keeps,
        shuts_to_rest,
    })
}

fn guards_cockpit() -> Cockpit {
    let lev_gate = range_of(
        -10.0,
        50.0,
        "deg",
        vec![
            mark("CUT", -10.0, 1.0),
            mark("IDLE", 0.0, 1.0),
            mark("MAX", 50.0, 1.0),
        ],
    );
    let rot_cross = Travel::Detents {
        places: vec![det("A", false), det("B", false), det("C", false)],
        rest: 0,
    };
    let on_off = || detents_2("OFF", "ON", false, 0);
    let mut controls = vec![
        ctrl(
            "sw.cover",
            ControlKind::Toggle,
            on_off(),
            guard_spec(GuardKind::Cover, Keeps::Every, true),
        ),
        ctrl(
            "sw.wire",
            ControlKind::Toggle,
            on_off(),
            guard_spec(GuardKind::Wire, Keeps::Every, false),
        ),
        ctrl(
            "sw.pull",
            ControlKind::Toggle,
            on_off(),
            guard_spec(GuardKind::Pull, Keeps::Every, false),
        ),
        ctrl(
            "lev.lift",
            ControlKind::Lever,
            lev_gate.clone(),
            guard_spec(GuardKind::Lift, Keeps::Crossing(-0.5), false),
        ),
        ctrl(
            "lev.gate",
            ControlKind::Lever,
            lev_gate,
            guard_spec(GuardKind::Gate, Keeps::Crossing(-0.5), false),
        ),
        ctrl(
            "rot.locked",
            ControlKind::Rotary,
            rot_cross,
            guard_spec(GuardKind::Gate, Keeps::Crossing(1.5), false),
        ),
    ];
    controls.extend(extra_controls(on_off()));
    Cockpit {
        panels: vec![Panel {
            id: "guards".to_owned(),
            title: "Guards".to_owned(),
            controls,
            indicators: Vec::new(),
        }],
    }
}

fn extra_controls(on_off: Travel) -> Vec<sim_aircraft_systems::Control> {
    vec![
        ctrl(
            "knob.ext",
            ControlKind::Knob,
            range_of(0.0, 100.0, "pct", Vec::new()),
            None,
        ),
        ctrl(
            "sw.sep_lift",
            ControlKind::Toggle,
            on_off,
            guard_spec(GuardKind::Lift, Keeps::Every, false),
        ),
        ctrl(
            "btn.sim",
            ControlKind::Button,
            detents_2("OFF", "PUSH", true, 0),
            None,
        ),
        ctrl(
            "cb.sim",
            ControlKind::Breaker,
            detents_2("IN", "OUT", false, 0),
            None,
        ),
    ]
}

fn guards_manifest() -> &'static str {
    r#"{"schema_version":1,"controls":[
      {"id":"sw.cover","prims":{"moving":["/R/Cov/Bat"],"follow":[]},"touch":[{"prims":["/R/Cov/Bat"],"centre":[0.0,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],"motion":[{"type":"turn","origin":[0.0,1.01,0.0],"axis":[1,0,0],"travel":{"OFF":0.0,"ON":0.5}}],"guard":{"kind":"cover","prims":["/R/Cov/Lid"],"motion":{"type":"turn","origin":[0.0,1.0,0.02],"axis":[1,0,0],"travel":{"shut":0.0,"open":-1.57}},"touch":{"prims":["/R/Cov/Lid"],"centre":[0.0,0.99,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.005,0.015]}}},
      {"id":"sw.wire","prims":{"moving":["/R/Wire/Bat"],"follow":[]},"touch":[{"prims":["/R/Wire/Bat"],"centre":[0.2,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],"motion":[{"type":"turn","origin":[0.2,1.01,0.0],"axis":[1,0,0],"travel":{"OFF":0.0,"ON":0.5}}],"guard":{"kind":"wire","prims":["/R/Wire/Tag"],"motion":{"type":"turn","origin":[0.2,1.0,0.02],"axis":[1,0,0],"travel":{"shut":0.0,"open":-1.57}},"touch":{"prims":["/R/Wire/Tag"],"centre":[0.2,0.99,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.005,0.015]}}},
      {"id":"sw.pull","prims":{"moving":["/R/Pull/Bat"],"follow":[]},"touch":[{"prims":["/R/Pull/Bat"],"centre":[0.4,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],"motion":[{"type":"turn","origin":[0.4,1.01,0.0],"axis":[1,0,0],"travel":{"OFF":0.0,"ON":0.5}}],"guard":{"kind":"pull","prims":["/R/Pull/Bat"],"motion":{"type":"slide","origin":[0.4,1.0,0.0],"axis":[0,-1,0],"travel":{"latched":0.0,"pulled":0.01}},"touch":{"prims":["/R/Pull/Bat"],"centre":[0.4,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}}},
      {"id":"lev.lift","prims":{"moving":["/R/Lift/Arm"],"follow":[]},"touch":[{"prims":["/R/Lift/Arm"],"centre":[0.6,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.015,0.03]}],"motion":[{"type":"turn","origin":[0.6,1.03,0.0],"axis":[1,0,0],"travel":{"least":-0.2,"most":0.8}}],"guard":{"kind":"lift","prims":["/R/Lift/Arm"],"motion":{"type":"slide","origin":[0.6,1.0,0.0],"axis":[0,0,1],"travel":{"latched":0.0,"lifted":0.008}},"touch":{"prims":["/R/Lift/Arm"],"centre":[0.6,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.015,0.03]}}},
      {"id":"lev.gate","prims":{"moving":["/R/Gate/Arm"],"follow":[]},"touch":[{"prims":["/R/Gate/Arm"],"centre":[0.8,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.015,0.03]}],"motion":[{"type":"turn","origin":[0.8,1.03,0.0],"axis":[1,0,0],"travel":{"least":-0.2,"most":0.8}}],"guard":{"kind":"gate","prims":[]}},
      {"id":"rot.locked","prims":{"moving":["/R/Rot/Knob"],"follow":[]},"touch":[{"prims":["/R/Rot/Knob"],"centre":[1.0,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.02,0.02,0.02]}],"motion":[{"type":"turn","origin":[1.0,1.0,0.0],"axis":[0,1,0],"travel":{"A":0.0,"B":0.5,"C":1.0}}],"guard":{"kind":"gate","prims":[]}},
      {"id":"knob.ext","prims":{"moving":["/R/Ext/Knob"],"follow":[]},
       "touch":[{"prims":["/R/Ext/Knob"],"centre":[1.2,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.02,0.02,0.02]}],
       "motion":[{"type":"turn","origin":[1.2,1.0,0.0],"axis":[0,1,0],"travel":{"least":0.0,"most":3.0}}]},
      {"id":"sw.sep_lift","prims":{"moving":["/R/Sep/Bat"],"follow":[]},
       "touch":[{"prims":["/R/Sep/Bat"],"centre":[1.4,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],
       "motion":[{"type":"turn","origin":[1.4,1.01,0.0],"axis":[1,0,0],"travel":{"OFF":0.0,"ON":0.5}}],
       "guard":{"kind":"lift","prims":["/R/Sep/Latch"],
         "motion":{"type":"slide","origin":[1.4,1.0,0.02],"axis":[0,0,1],"travel":{"latched":0.0,"lifted":0.01}},
         "touch":{"prims":["/R/Sep/Latch"],"centre":[1.4,0.99,0.025],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.012,0.008,0.008]}}},
      {"id":"btn.sim","prims":{"moving":["/R/BtnS"],"follow":[]},
       "touch":[{"prims":["/R/BtnS"],"centre":[1.6,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],
       "motion":[{"type":"slide","origin":[1.6,1.0,0.0],"axis":[0,1,0],"travel":{"OFF":0.0,"PUSH":0.004}}]},
      {"id":"cb.sim","prims":{"moving":["/R/CbS"],"follow":[]},
       "touch":[{"prims":["/R/CbS"],"centre":[1.8,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],
       "motion":[{"type":"slide","origin":[1.8,1.0,0.0],"axis":[0,-1,0],"travel":{"IN":0.0,"OUT":0.015}}]}
    ]}"#
}

#[test]
fn two_hands_hold_spring_guard_open_while_second_hand_works_control() {
    let mut rig = Rig::new();
    let pull = rig.cockpit.find("sw.pull").unwrap();
    let ray = ray_to(0.4, 1.0, 0.0);

    assert_eq!(
        rig.send(PointerEvent::GuardPress { hand: 1, ray }),
        [ControlWork::Guard { open: true }]
    );
    assert!(rig.session.has_held_guards());

    assert_eq!(
        rig.click(2, ray, false),
        [
            ControlWork::ToDetent(1),
            ControlWork::Release,
            ControlWork::Guard { open: true }
        ]
    );
    assert!(rig.pos.standing(pull).unwrap().guard_open);
    assert_eq!(rig.pos.detent(pull), Some(1));

    assert_eq!(
        rig.send(PointerEvent::Release { hand: 1 }),
        [ControlWork::Release]
    );
    assert!(!rig.pos.standing(pull).unwrap().guard_open);
    assert!(!rig.session.has_held_guards());
}

#[test]
fn one_mouse_guard_press_leaves_spring_guard_open_until_used_or_cancelled() {
    let mut rig = Rig::new();
    let gate = rig.cockpit.find("lev.gate").unwrap();
    let ray = ray_to(0.8, 1.0, 0.0);

    assert_eq!(rig.click(0, ray, true), [ControlWork::Guard { open: true }]);
    assert!(rig.pos.standing(gate).unwrap().guard_open);
    assert!(rig.session.has_held_guards());

    assert_eq!(rig.send(PointerEvent::Press { hand: 0, ray }), []);
    assert_eq!(
        rig.send(PointerEvent::Drag {
            hand: 0,
            delta_px: [-40.0, 0.0]
        }),
        [ControlWork::To(-10.0)]
    );
    assert_eq!(
        rig.send(PointerEvent::Release { hand: 0 }),
        [ControlWork::Release]
    );
    assert!(!rig.pos.standing(gate).unwrap().guard_open);
    assert!(!rig.session.has_held_guards());

    let lift = rig.cockpit.find("lev.lift").unwrap();
    rig.click(0, ray_to(0.6, 1.0, 0.0), true);
    assert!(rig.pos.standing(lift).unwrap().guard_open);
    let cancelled = rig.session.cancel(&rig.cockpit);
    assert_eq!(cancelled.len(), 1);
    apply_all(&rig.cockpit, &mut rig.pos, &cancelled);
    assert!(!rig.pos.standing(lift).unwrap().guard_open);
}

#[test]
fn refused_guard_moves_stop_and_external_refusal_reanchors_drag() {
    let mut rig = Rig::new();
    let rot = rig.cockpit.find("rot.locked").unwrap();
    let rot_ray = ray_to(1.0, 1.0, 0.0);

    rig.send(PointerEvent::Press {
        hand: 0,
        ray: rot_ray,
    });
    assert_eq!(
        rig.send(PointerEvent::Drag {
            hand: 0,
            delta_px: [56.0, 0.0]
        }),
        [ControlWork::ToDetent(1)]
    );
    assert_eq!(rig.pos.detent(rot), Some(1));
    assert!(
        rig.send(PointerEvent::Wheel {
            ray: rot_ray,
            steps: 1
        })
        .is_empty()
    );
    rig.send(PointerEvent::Release { hand: 0 });

    let wheel_lev = rig.send(PointerEvent::Wheel {
        ray: ray_to(0.6, 1.0, 0.0),
        steps: -1,
    });
    match wheel_lev.as_slice() {
        [ControlWork::To(v)] => assert!((*v - -0.5).abs() < 1e-3, "{v}"),
        other => panic!("expected stop against guard, got {other:?}"),
    }

    // External refusal: caller refuses to apply first drag, so session must re-anchor at 0.0.
    let ext = rig.cockpit.find("knob.ext").unwrap();
    let ext_ray = ray_to(1.2, 1.0, 0.0);
    rig.send(PointerEvent::Press {
        hand: 0,
        ray: ext_ray,
    });
    let first = rig.session.handle(
        PointerEvent::Drag {
            hand: 0,
            delta_px: [40.0, 0.0],
        },
        SimInstant::START,
        &rig.cockpit,
        &rig.scene,
        &rig.pos,
        &rig.poses,
    );
    assert_eq!(works(&first), [ControlWork::To(25.0)]);
    assert_eq!(rig.pos.value(ext), Some(0.0));
    let next = SimInstant::START.advanced(TickSpan::from_ticks(1));
    let second = rig.session.handle(
        PointerEvent::Drag {
            hand: 0,
            delta_px: [16.0, 0.0],
        },
        next,
        &rig.cockpit,
        &rig.scene,
        &rig.pos,
        &rig.poses,
    );
    assert_eq!(works(&second), [ControlWork::To(10.0)]);
    apply_all(&rig.cockpit, &mut rig.pos, &second);
    assert_eq!(rig.pos.standing(ext).unwrap().at, Place::At(10.0));
}

#[test]
fn cover_shuts_to_rest_and_broken_wire_never_reseals() {
    let mut rig = Rig::new();
    let cov = rig.cockpit.find("sw.cover").unwrap();
    let cov_ray = ray_to(0.0, 1.0, 0.0);
    assert_eq!(
        rig.click(0, cov_ray, false),
        [ControlWork::Guard { open: true }]
    );
    assert_eq!(rig.click(0, cov_ray, false), [ControlWork::ToDetent(1)]);
    assert_eq!(rig.pos.detent(cov), Some(1));
    assert_eq!(
        rig.click(0, cov_ray, true),
        [ControlWork::Guard { open: false }]
    );
    assert!(!rig.pos.standing(cov).unwrap().guard_open);
    assert_eq!(rig.pos.detent(cov), Some(0));

    let wire = rig.cockpit.find("sw.wire").unwrap();
    let wire_ray = ray_to(0.2, 1.0, 0.0);
    assert_eq!(
        rig.click(0, wire_ray, false),
        [ControlWork::Guard { open: true }]
    );
    assert!(rig.pos.standing(wire).unwrap().guard_open);
    assert!(rig.click(0, wire_ray, true).is_empty());
    assert!(
        rig.send(PointerEvent::Wheel {
            ray: wire_ray,
            steps: -1
        })
        .is_empty()
    );
}

#[test]
fn plain_press_and_drag_obey_shut_spring_guards() {
    let mut rig = Rig::new();
    let pull = rig.cockpit.find("sw.pull").unwrap();
    let pull_ray = ray_to(0.4, 1.0, 0.0);
    assert_eq!(rig.click(0, pull_ray, false), [ControlWork::Release]);
    assert!(!rig.pos.standing(pull).unwrap().guard_open);
    assert_eq!(rig.pos.detent(pull), Some(0));

    // Plain drag on lev.lift stops against the shut Crossing(-0.5) latch and re-anchors there.
    let lift = rig.cockpit.find("lev.lift").unwrap();
    rig.send(PointerEvent::Press {
        hand: 0,
        ray: ray_to(0.6, 1.0, 0.0),
    });
    let hit_stop = rig.send(PointerEvent::Drag {
        hand: 0,
        delta_px: [-40.0, 0.0],
    });
    match hit_stop.as_slice() {
        [ControlWork::To(v)] => assert!((*v - -0.5).abs() < 1e-3, "{v}"),
        other => panic!("expected stop at -0.5, got {other:?}"),
    }
    assert!(!rig.pos.standing(lift).unwrap().guard_open);
    let back_up = rig.send(PointerEvent::Drag {
        hand: 0,
        delta_px: [16.0, 0.0],
    });
    match back_up.as_slice() {
        [ControlWork::To(v)] => assert!((*v - 5.5).abs() < 1e-2, "{v}"),
        other => panic!("expected immediate drag from -0.5, got {other:?}"),
    }
    rig.send(PointerEvent::Release { hand: 0 });
}

#[test]
fn separate_lift_guard_works_with_two_hands_and_one_mouse() {
    let mut rig = Rig::new();
    let sw = rig.cockpit.find("sw.sep_lift").unwrap();
    let latch_ray = ray_to(1.4, 1.0, 0.025);
    let sw_ray = ray_to(1.4, 1.0, 0.0);

    // One mouse: click latch box (stays open), then click switch box (moves and shuts latch).
    assert_eq!(
        rig.click(0, latch_ray, false),
        [ControlWork::Guard { open: true }]
    );
    assert!(rig.pos.standing(sw).unwrap().guard_open);
    assert_eq!(
        rig.click(0, sw_ray, false),
        [ControlWork::ToDetent(1), ControlWork::Release]
    );
    assert!(!rig.pos.standing(sw).unwrap().guard_open);
    assert_eq!(rig.pos.detent(sw), Some(1));

    // Reversed two-hand release: hand 1 lifts off latch while hand 2 still holds switch;
    // latch shuts only once hand 2 also lifts.
    assert_eq!(
        rig.send(PointerEvent::Press {
            hand: 1,
            ray: latch_ray
        }),
        [ControlWork::Guard { open: true }]
    );
    rig.send(PointerEvent::Press {
        hand: 2,
        ray: sw_ray,
    });
    assert!(rig.send(PointerEvent::Release { hand: 1 }).is_empty());
    assert!(rig.pos.standing(sw).unwrap().guard_open);
    assert_eq!(
        rig.send(PointerEvent::Release { hand: 2 }),
        [ControlWork::ToDetent(0), ControlWork::Release]
    );
    assert!(!rig.pos.standing(sw).unwrap().guard_open);
    assert_eq!(rig.pos.detent(sw), Some(0));
}

#[test]
fn two_hands_work_independent_controls_and_wheel_shuts_sticky_guard() {
    let mut rig = Rig::new();
    let btn = rig.cockpit.find("btn.sim").unwrap();
    let cb = rig.cockpit.find("cb.sim").unwrap();

    assert_eq!(
        rig.send(PointerEvent::Press {
            hand: 1,
            ray: ray_to(1.6, 1.0, 0.0)
        }),
        [ControlWork::ToDetent(1)]
    );
    assert_eq!(
        rig.click(2, ray_to(1.8, 1.0, 0.0), false),
        [ControlWork::ToDetent(1)]
    );
    assert_eq!(rig.pos.detent(btn), Some(1));
    assert_eq!(rig.pos.detent(cb), Some(1));
    assert_eq!(
        rig.send(PointerEvent::Release { hand: 1 }),
        [ControlWork::Release]
    );
    assert_eq!(rig.pos.detent(btn), Some(0));
    assert_eq!(rig.pos.detent(cb), Some(1));

    // Wheel over a control whose spring guard was opened with one mouse shuts it afterwards.
    let gate = rig.cockpit.find("lev.gate").unwrap();
    let gate_ray = ray_to(0.8, 1.0, 0.0);
    assert_eq!(
        rig.click(0, gate_ray, true),
        [ControlWork::Guard { open: true }]
    );
    assert!(rig.pos.standing(gate).unwrap().guard_open);
    assert_eq!(
        rig.send(PointerEvent::Wheel {
            ray: gate_ray,
            steps: -1
        }),
        [ControlWork::To(-3.0), ControlWork::Release]
    );
    assert!(!rig.pos.standing(gate).unwrap().guard_open);
}
