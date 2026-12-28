use glam::DMat4;
use sim_aircraft_systems::{Cockpit, ControlKind, Panel};
use sim_core::ControlWork;

use super::{ctrl, detents_2, mark, range_of};
use crate::{Cockpit3dError, CockpitScene, PoseBuffer};

fn one_panel(controls: Vec<sim_aircraft_systems::Control>) -> Cockpit {
    Cockpit {
        panels: vec![Panel {
            id: "travel".to_owned(),
            title: "Travel".to_owned(),
            controls,
            indicators: Vec::new(),
        }],
    }
}

#[test]
fn asymmetric_range_stands_at_zero_travel_at_rest() {
    let cockpit = one_panel(vec![ctrl(
        "col.pitch",
        ControlKind::Lever,
        range_of(-15.0, 19.0, "deg", Vec::new()),
        None,
    )]);
    let json = r#"{
      "schema_version": 1,
      "controls": [{
        "id": "col.pitch",
        "prims": {"moving": ["/R/Col"], "follow": []},
        "touch": [{"prims": ["/R/Col"], "centre": [0, 1, 0], "axes": [[1,0,0],[0,1,0],[0,0,1]], "half": [0.02,0.02,0.1]}],
        "motion": [{"type": "turn", "origin": [0, 1, 0], "axis": [1, 0, 0], "travel": {"least": -0.2, "most": 0.2}}]
      }]
    }"#;
    let scene = CockpitScene::from_json(json, &cockpit).unwrap();
    let id = cockpit.find("col.pitch").unwrap();
    let prim = scene.prim_index("/R/Col").unwrap();
    let mut pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();

    scene.evaluate(&pos, &Default::default(), &mut poses);
    let rest_m = poses.prim_transform(prim).unwrap();
    assert!(rest_m.abs_diff_eq(DMat4::IDENTITY, 1e-12), "{rest_m:?}");

    for (value, expected_rad) in [
        (-15.0, -0.2_f64),
        (-7.5, -0.1),
        (0.0, 0.0),
        (9.5, 0.1),
        (19.0, 0.2),
    ] {
        cockpit.work(&mut pos, id, ControlWork::To(value)).unwrap();
        scene.evaluate(&pos, &Default::default(), &mut poses);
        let m = poses.prim_transform(prim).unwrap();
        let angle = m.y_axis.z.atan2(m.y_axis.y);
        assert!(
            (angle - expected_rad).abs() < 1e-9,
            "at {value}: got {angle}, expected {expected_rad}"
        );
    }
}

#[test]
fn validation_rejects_non_zero_travel_at_rest() {
    let bad_detent = one_panel(vec![ctrl(
        "sw.a",
        ControlKind::Toggle,
        detents_2("OFF", "ON", false, 0),
        None,
    )]);
    let json_det = r#"{"schema_version":1,"controls":[{"id":"sw.a","prims":{"moving":["/R/A"],"follow":[]},
      "touch":[],"motion":[{"type":"turn","origin":[0,0,0],"axis":[1,0,0],"travel":{"OFF":0.1,"ON":0.5}}]}]}"#;
    assert!(matches!(
        CockpitScene::from_json(json_det, &bad_detent),
        Err(Cockpit3dError::NonZeroRestTravel { .. })
    ));

    let bad_least = one_panel(vec![ctrl(
        "lev.a",
        ControlKind::Lever,
        range_of(0.0, 100.0, "pct", Vec::new()),
        None,
    )]);
    let json_least = r#"{"schema_version":1,"controls":[{"id":"lev.a","prims":{"moving":["/R/A"],"follow":[]},
      "touch":[],"motion":[{"type":"slide","origin":[0,0,0],"axis":[0,1,0],"travel":{"least":0.05,"most":0.2}}]}]}"#;
    assert!(matches!(
        CockpitScene::from_json(json_least, &bad_least),
        Err(Cockpit3dError::NonZeroRestTravel { .. })
    ));

    let bad_most = one_panel(vec![ctrl(
        "lev.b",
        ControlKind::Lever,
        range_of(-10.0, -2.0, "deg", Vec::new()),
        None,
    )]);
    let json_most = r#"{"schema_version":1,"controls":[{"id":"lev.b","prims":{"moving":["/R/B"],"follow":[]},
      "touch":[],"motion":[{"type":"slide","origin":[0,0,0],"axis":[0,1,0],"travel":{"least":-0.2,"most":0.05}}]}]}"#;
    assert!(matches!(
        CockpitScene::from_json(json_most, &bad_most),
        Err(Cockpit3dError::NonZeroRestTravel { .. })
    ));

    let bad_marks = one_panel(vec![ctrl(
        "lev.c",
        ControlKind::Lever,
        range_of(
            0.0,
            1.0,
            "norm",
            vec![mark("IDLE", 0.0, 0.05), mark("MAX", 1.0, 0.05)],
        ),
        None,
    )]);
    let json_marks = r#"{"schema_version":1,"controls":[{"id":"lev.c","prims":{"moving":["/R/C"],"follow":[]},
      "touch":[],"motion":[{"type":"slide","origin":[0,0,0],"axis":[0,1,0],"travel":{"IDLE":0.05,"MAX":0.2}}]}]}"#;
    assert!(matches!(
        CockpitScene::from_json(json_marks, &bad_marks),
        Err(Cockpit3dError::NonZeroRestTravel { .. })
    ));
}
