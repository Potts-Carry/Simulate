use super::{ctrl, detents_2, range_of};
use crate::{CockpitScene, PoseBuffer};
use glam::DVec3;
use sim_aircraft_systems::{Cockpit, ControlKind, Panel};
use sim_core::ControlWork;

/// A column that tilts, a wheel that turns on it, and a button on the wheel that names its
/// carriers as `carried_by`.
fn scene_with(carried_by: &str) -> (Cockpit, CockpitScene) {
    let lever = |id| {
        let travel = range_of(-1.0, 1.0, "norm", Vec::new());
        ctrl(id, ControlKind::Lever, travel, None)
    };
    let push = detents_2("OFF", "PUSH", true, 0);
    let cockpit = Cockpit {
        panels: vec![Panel {
            id: "main".to_owned(),
            title: "Main".to_owned(),
            controls: vec![
                lever("ctl.column"),
                lever("ctl.wheel"),
                ctrl("btn.talk", ControlKind::Button, push, None),
            ],
            indicators: Vec::new(),
        }],
    };
    let manifest = format!(
        r#"{{"schema_version":1,"controls":[
          {{"id":"ctl.column","prims":{{"moving":["/R/Column"]}},
           "touch":[{{"prims":["/R/Column"],"centre":[0,0.5,0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.02,0.3,0.02]}}],
           "motion":[{{"type":"turn","origin":[0,0,0],"axis":[1,0,0],"travel":{{"least":-0.2,"most":0.2}}}}]}},
          {{"id":"ctl.wheel","prims":{{"moving":["/R/Wheel"]}},"carried_by":["ctl.column"],
           "touch":[{{"prims":["/R/Wheel"],"centre":[0,1,0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.2,0.1,0.02]}}],
           "motion":[{{"type":"turn","origin":[0,1,0],"axis":[0,0,1],"travel":{{"least":-1.5,"most":1.5}}}}]}},
          {{"id":"btn.talk","prims":{{"moving":["/R/Talk"]}},"carried_by":{carried_by},
           "touch":[{{"prims":["/R/Talk"],"centre":[0.15,1,0.03],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}}],
           "motion":[{{"type":"slide","origin":[0.15,1,0.03],"axis":[0,0,-1],"travel":{{"OFF":0,"PUSH":0.002}}}}]}}
        ]}}"#
    );
    let scene = CockpitScene::from_json(&manifest, &cockpit).unwrap();
    (cockpit, scene)
}

#[test]
fn each_carrier_moves_a_control_once_however_the_chain_is_named() {
    let at = DVec3::new(0.15, 1.0, 0.03);
    // The wheel turns the button about its own hub, then the column takes both along.
    let (turn, tilt) = (0.5_f64 * 1.5, -0.5_f64 * 0.2);
    let turned = DVec3::new(0.15 * turn.cos(), 1.0 + 0.15 * turn.sin(), 0.03);
    let expected = DVec3::new(
        turned.x,
        turned.y * tilt.cos() - turned.z * tilt.sin(),
        turned.y * tilt.sin() + turned.z * tilt.cos(),
    );
    for chain in [
        r#"["ctl.wheel"]"#,
        r#"["ctl.column","ctl.wheel"]"#,
        r#"["ctl.wheel","ctl.column"]"#,
    ] {
        let (cockpit, scene) = scene_with(chain);
        let mut positions = cockpit.at_rest();
        for (id, value) in [("ctl.column", -0.5), ("ctl.wheel", 0.5)] {
            let id = cockpit.find(id).unwrap();
            let work = ControlWork::To(value);
            cockpit.work(&mut positions, id, work).unwrap();
        }
        let mut poses = PoseBuffer::default();
        scene.evaluate(&positions, &Default::default(), &mut poses);
        let talk = scene.prim_index("/R/Talk").unwrap();
        let stands = poses.prim_transform(talk).unwrap().transform_point3(at);
        assert!(
            (stands - expected).length() < 1e-12,
            "{chain}: {stands} {expected}"
        );
    }
}
