//! A knob that turns without an end, under the wheel and under a drag.

use sim_aircraft_systems::{Cockpit, ControlKind, Panel, Positions, Travel};
use sim_core::{ControlWork, CrewAction, SimInstant};

use super::{apply_all, ctrl, ray_to};
use crate::{Cockpit3dError, CockpitScene, HitTarget, PointerEvent, PointerSession, PoseBuffer};

/// The turn of the knob for one step, radians.
const STEP: f64 = 0.25;

fn cockpit() -> Cockpit {
    Cockpit {
        panels: vec![Panel {
            id: "radio".to_owned(),
            title: "Radio".to_owned(),
            controls: vec![ctrl("tuning", ControlKind::Knob, Travel::Endless, None)],
            indicators: Vec::new(),
        }],
    }
}

fn manifest(travel: &str) -> String {
    about([0.0, 1.0, 0.0], travel)
}

/// The knob, found by its box at 0, 1, 0, with its axis through `origin`.
fn about(origin: [f64; 3], travel: &str) -> String {
    format!(
        r#"{{"schema_version":1,"controls":[{{"id":"tuning",
        "prims":{{"moving":["/R/Knob"],"follow":[]}},
        "touch":[{{"prims":["/R/Knob"],"centre":[0,1,0],
                   "axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}}],
        "motion":[{{"type":"turn","origin":{origin:?},"axis":[1,0,0],"travel":{travel}}}]}}]}}"#
    )
}

struct Rig {
    cockpit: Cockpit,
    scene: CockpitScene,
    pos: Positions,
    poses: PoseBuffer,
    session: PointerSession,
}

impl Rig {
    fn new() -> Self {
        Self::about([0.0, 1.0, 0.0])
    }

    fn about(origin: [f64; 3]) -> Self {
        let cockpit = cockpit();
        let travel = format!(r#"{{"step":{STEP}}}"#);
        let scene = CockpitScene::from_json(&about(origin, &travel), &cockpit).unwrap();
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

    /// What `event` asks of the knob, carried out.
    fn send(&mut self, event: PointerEvent) -> Vec<ControlWork> {
        let actions = self.session.handle(
            event,
            SimInstant::START,
            &self.cockpit,
            &self.scene,
            &self.pos,
            &self.poses,
        );
        apply_all(&self.cockpit, &mut self.pos, &actions);
        self.scene
            .evaluate(&self.pos, &Default::default(), &mut self.poses);
        actions
            .iter()
            .map(|action| match *action {
                CrewAction::WorkControl { work, .. } => work,
                other => panic!("unexpected action {other:?}"),
            })
            .collect()
    }

    fn turned(&self) -> i32 {
        self.pos
            .turned(self.cockpit.find("tuning").unwrap())
            .unwrap()
    }

    fn angle(&self) -> f64 {
        let prim = self.scene.prim_index("/R/Knob").unwrap();
        let turned = self.poses.prim_transform(prim).unwrap();
        turned.y_axis.z.atan2(turned.y_axis.y)
    }
}

#[test]
fn the_wheel_turns_it_by_its_notches_and_it_is_seen_to_turn() {
    let mut rig = Rig::new();
    let ray = ray_to(0.0, 1.0, 0.0);
    let turn = |rig: &mut Rig, steps| rig.send(PointerEvent::Wheel { ray, steps });
    assert_eq!(turn(&mut rig, 3), [ControlWork::Turn(3)]);
    assert!((rig.angle() - 3.0 * STEP).abs() < 1e-9);
    assert_eq!(turn(&mut rig, -5), [ControlWork::Turn(-5)]);
    assert!((rig.angle() + 2.0 * STEP).abs() < 1e-9);
    // Round and round: no number of notches brings it to an end.
    for _ in 0..100 {
        turn(&mut rig, 9);
    }
    assert_eq!(rig.turned(), 898);
}

#[test]
fn a_drag_turns_it_step_by_step_and_a_click_alone_does_not() {
    let mut rig = Rig::new();
    let ray = ray_to(0.0, 1.0, 0.0);
    assert_eq!(rig.send(PointerEvent::Press { hand: 0, ray }), []);
    let mut drag = |x| {
        rig.send(PointerEvent::Drag {
            hand: 0,
            delta_px: [x, 0.0],
        })
    };
    assert_eq!(drag(5.0), []);
    assert_eq!(drag(7.0), [ControlWork::Turn(1)]);
    assert_eq!(drag(24.0), [ControlWork::Turn(2)]);
    assert_eq!(drag(-60.0), [ControlWork::Turn(-5)]);
    assert_eq!(rig.send(PointerEvent::Release { hand: 0 }), []);
    assert_eq!(rig.turned(), -2);
    assert_eq!(rig.send(PointerEvent::Press { hand: 0, ray }), []);
    assert_eq!(rig.send(PointerEvent::Release { hand: 0 }), []);
    assert_eq!(rig.turned(), -2);
}

#[test]
fn a_hand_finds_it_where_it_stands_however_far_it_was_turned() {
    // The rim of a wheel that stands half out of the panel, before its axle.
    let mut rig = Rig::about([0.0, 1.012, 0.0]);
    let on = ray_to(0.0, 1.0, 0.0);
    let turn = |rig: &mut Rig, ray| rig.send(PointerEvent::Wheel { ray, steps: 1 });
    for step in 0..30 {
        assert_eq!(turn(&mut rig, on), [ControlWork::Turn(1)], "step {step}");
        for beside in [[0.0, 0.0108], [0.0108, 0.0]] {
            let ray = ray_to(beside[0], 1.0, beside[1]);
            assert_eq!(turn(&mut rig, ray), [], "step {step}, {beside:?}");
        }
    }
}

#[test]
fn its_sign_is_its_label_and_its_motion_needs_a_step() {
    let rig = Rig::new();
    let id = rig.cockpit.find("tuning").unwrap();
    let sign = crate::control_sign(&rig.cockpit, &rig.pos, id, HitTarget::Control);
    assert_eq!(sign.as_deref(), Some("tuning"));
    for travel in ["{}", r#"{"step":0.0}"#, r#"{"least":0.0,"most":1.0}"#] {
        assert!(
            matches!(
                CockpitScene::from_json(&manifest(travel), &rig.cockpit),
                Err(Cockpit3dError::MissingTravel { .. })
            ),
            "{travel}"
        );
    }
}
