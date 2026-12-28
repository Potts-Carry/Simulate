use sim_aircraft_systems::{Cockpit, ControlKind, Panel, Positions, Travel};
use sim_core::{ControlWork, CrewAction, SimInstant};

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
        let cockpit = hands_cockpit();
        let scene = CockpitScene::from_json(hands_manifest(), &cockpit).unwrap();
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

    fn click(&mut self, ray: Ray) -> Vec<ControlWork> {
        let mut out = self.send(PointerEvent::Press { hand: 0, ray });
        out.extend(self.send(PointerEvent::Release { hand: 0 }));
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
                ctrl(
                    "tog.2",
                    ControlKind::Toggle,
                    detents_2("OFF", "ON", false, 0),
                    None,
                ),
                ctrl("open.0", ControlKind::Opening, Travel::Fixed, None),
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
       "motion":[{"type":"slide","origin":[1.6,1.0,0.0],"axis":[0,-1,0],"travel":{"IN":0.0,"OUT":0.015}}]},
      {"id":"tog.2","prims":{"moving":["/R/Tog2"],"follow":[]},
       "touch":[{"prims":["/R/Tog2"],"centre":[1.8,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.02]}],
       "motion":[{"type":"slide","origin":[1.8,1.0,0.0],"axis":[0,0,1],"travel":{"OFF":0.0,"ON":0.02}}]},
      {"id":"open.0","prims":{"moving":[],"follow":[]},
       "touch":[{"prims":[],"centre":[2.0,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.02,0.02,0.02]}],
       "motion":[]}
    ]}"#
}

#[test]
fn clicking_range_controls_does_not_move_them_while_drag_and_wheel_do() {
    let mut rig = Rig::new();
    for (name, x) in [("lev.r", 0.0), ("knob.r", 0.2), ("wheel.r", 0.4)] {
        let id = rig.cockpit.find(name).unwrap();
        let before = rig.pos.value(id).unwrap();
        assert!(rig.click(ray_to(x, 1.0, 0.0)).is_empty(), "{name}");
        assert_eq!(rig.pos.value(id), Some(before));
    }

    let lev = rig.cockpit.find("lev.r").unwrap();
    let wheel_acts = rig.send(PointerEvent::Wheel {
        ray: ray_to(0.0, 1.0, 0.0),
        steps: 2,
    });
    assert_eq!(wheel_acts, [ControlWork::To(5.0), ControlWork::To(10.0)]);
    assert_eq!(rig.pos.value(lev), Some(10.0));

    rig.cockpit
        .work(&mut rig.pos, lev, ControlWork::To(47.0))
        .unwrap();
    let mark_acts = rig.session.handle(
        PointerEvent::Wheel {
            ray: ray_to(0.0, 1.0, 0.0),
            steps: 2,
        },
        SimInstant::START.advanced(sim_core::TickSpan::from_ticks(1)),
        &rig.cockpit,
        &rig.scene,
        &rig.pos,
        &rig.poses,
    );
    assert_eq!(
        works(&mark_acts),
        [ControlWork::To(50.0), ControlWork::To(55.0)]
    );
}

#[test]
fn detent_drag_and_wheel_emit_every_intermediate_place() {
    let mut rig = Rig::new();
    let rot = rig.cockpit.find("rot.4").unwrap();
    let ray = ray_to(0.6, 1.0, 0.0);

    rig.send(PointerEvent::Press { hand: 0, ray });
    let drag_up = rig.send(PointerEvent::Drag {
        hand: 0,
        delta_px: [84.0, 0.0],
    });
    assert_eq!(
        drag_up,
        [
            ControlWork::ToDetent(1),
            ControlWork::ToDetent(2),
            ControlWork::ToDetent(3)
        ]
    );
    let drag_down = rig.send(PointerEvent::Drag {
        hand: 0,
        delta_px: [-84.0, 0.0],
    });
    assert_eq!(
        drag_down,
        [
            ControlWork::ToDetent(2),
            ControlWork::ToDetent(1),
            ControlWork::ToDetent(0)
        ]
    );
    rig.send(PointerEvent::Release { hand: 0 });

    let wheel_up = rig.send(PointerEvent::Wheel { ray, steps: 3 });
    assert_eq!(
        wheel_up,
        [
            ControlWork::ToDetent(1),
            ControlWork::ToDetent(2),
            ControlWork::ToDetent(3)
        ]
    );
    assert_eq!(rig.pos.detent(rot), Some(3));
}

#[test]
fn side_click_steps_one_place_and_stops_without_wrapping() {
    let mut rig = Rig::new();
    let rot = rig.cockpit.find("rot.4").unwrap();
    assert!(rig.click(ray_to(0.59, 1.0, 0.0)).is_empty());

    for expected in [1_u8, 2, 3] {
        assert_eq!(
            rig.click(ray_to(0.61, 1.0, 0.0)),
            [ControlWork::ToDetent(expected)]
        );
    }
    assert!(rig.click(ray_to(0.61, 1.0, 0.0)).is_empty());
    assert_eq!(rig.pos.detent(rot), Some(3));

    let sld = rig.cockpit.find("sld.3").unwrap();
    assert_eq!(
        rig.click(ray_to(1.0, 1.0, 0.02)),
        [ControlWork::ToDetent(1)]
    );
    assert_eq!(rig.pos.detent(sld), Some(1));
}

#[test]
fn buttons_push_hold_and_release_matching_flat_page() {
    let mut rig = Rig::new();
    let bm = rig.cockpit.find("btn.m").unwrap();
    assert_eq!(
        rig.send(PointerEvent::Press {
            hand: 0,
            ray: ray_to(1.2, 1.0, 0.0),
        }),
        [ControlWork::ToDetent(1)]
    );
    assert_eq!(rig.pos.detent(bm), Some(1));
    assert_eq!(
        rig.send(PointerEvent::Release { hand: 0 }),
        [ControlWork::Release]
    );
    assert_eq!(rig.pos.detent(bm), Some(0));

    let bl = rig.cockpit.find("btn.l").unwrap();
    for expected in [1_u8, 2, 0] {
        assert_eq!(
            rig.send(PointerEvent::Press {
                hand: 0,
                ray: ray_to(1.4, 1.0, 0.0),
            }),
            [ControlWork::ToDetent(expected)]
        );
        assert!(rig.send(PointerEvent::Release { hand: 0 }).is_empty());
        assert_eq!(rig.pos.detent(bl), Some(expected));
    }
}

#[test]
fn momentary_toggle_and_breaker_match_flat_page_rules() {
    let mut rig = Rig::new();
    let tog = rig.cockpit.find("tog.mom").unwrap();
    assert_eq!(
        rig.send(PointerEvent::Press {
            hand: 0,
            ray: ray_to(0.8, 1.0, 0.015),
        }),
        [ControlWork::ToDetent(2)]
    );
    assert_eq!(rig.pos.detent(tog), Some(2));
    assert_eq!(
        rig.send(PointerEvent::Release { hand: 0 }),
        [ControlWork::Release]
    );
    assert_eq!(rig.pos.detent(tog), Some(1));

    let cb = rig.cockpit.find("cb.f").unwrap();
    for (z, expected) in [(0.008, 1_u8), (-0.008, 0)] {
        assert_eq!(
            rig.click(ray_to(1.6, 1.0, z)),
            [ControlWork::ToDetent(expected)]
        );
        assert_eq!(rig.pos.detent(cb), Some(expected));
    }

    // 2-place toggle upper side steps OFF -> ON, then stops at ON (now centred at z=0.02).
    let tog2 = rig.cockpit.find("tog.2").unwrap();
    assert_eq!(
        rig.click(ray_to(1.8, 1.0, 0.015)),
        [ControlWork::ToDetent(1)]
    );
    assert!(rig.click(ray_to(1.8, 1.0, 0.035)).is_empty());
    assert_eq!(rig.pos.detent(tog2), Some(1));
}

#[test]
fn opening_fixed_control_emits_nothing_for_all_events() {
    let mut rig = Rig::new();
    let ray = ray_to(2.0, 1.0, 0.0);
    assert!(rig.send(PointerEvent::Press { hand: 0, ray }).is_empty());
    assert!(
        rig.send(PointerEvent::Drag {
            hand: 0,
            delta_px: [30.0, 0.0],
        })
        .is_empty()
    );
    assert!(rig.send(PointerEvent::Release { hand: 0 }).is_empty());
    assert!(rig.send(PointerEvent::Wheel { ray, steps: 2 }).is_empty());
}
