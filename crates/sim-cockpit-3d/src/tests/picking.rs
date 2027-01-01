use glam::DVec3;
use sim_aircraft_systems::{Cockpit, ControlKind, GuardKind, Panel, Travel};
use sim_core::ControlWork;

use super::{ctrl, detents_2, guard_of, range_of, ray_to};
use crate::{CockpitScene, HitTarget, PoseBuffer, Ray};

fn box_entry(id: &str, cy: f64, hy: f64, hx: f64, hz: f64) -> String {
    format!(
        r#"{{"id":"{id}","prims":{{"moving":["/R/{id}"],"follow":[]}},
            "touch":[{{"prims":["/R/{id}"],"centre":[0.0,{cy},0.0],
              "axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[{hx},{hy},{hz}]}}],
            "motion":[{{"type":"slide","origin":[0.0,{cy},0.0],"axis":[0,1,0],
              "travel":{{"OFF":0.0,"ON":0.01}}}}]}}"#
    )
}

fn cycle_cockpit() -> Cockpit {
    Cockpit {
        panels: vec![Panel {
            id: "cycle".to_owned(),
            title: "Cycle".to_owned(),
            controls: vec![
                ctrl(
                    "box.a",
                    ControlKind::Toggle,
                    detents_2("OFF", "ON", false, 0),
                    None,
                ),
                ctrl(
                    "box.b",
                    ControlKind::Toggle,
                    detents_2("OFF", "ON", false, 0),
                    None,
                ),
                ctrl(
                    "box.c",
                    ControlKind::Toggle,
                    detents_2("OFF", "ON", false, 0),
                    None,
                ),
                ctrl(
                    "box.d",
                    ControlKind::Toggle,
                    detents_2("OFF", "ON", false, 0),
                    None,
                ),
                ctrl(
                    "box.e",
                    ControlKind::Toggle,
                    detents_2("OFF", "ON", false, 0),
                    None,
                ),
            ],
            indicators: Vec::new(),
        }],
    }
}

#[test]
fn pick_order_is_independent_across_cycle_and_shuffles() {
    // Ray along +Y from origin hits:
    //   A: [0.5, 1.5], half [0.5, 0.5, 0.5] -> vol 1.0 (encloses C)
    //   B: [0.7, 0.8], half [2.0, 0.05, 2.0] -> vol 1.6 (larger than A, nearer than C)
    //   C: [1.0, 1.1], half [0.05, 0.05, 0.05] -> vol 0.001 (small inside A, behind B)
    //   D: [1.2, 1.3], half [0.4, 0.05, 0.4] -> vol 0.064 (behind B and C)
    //   E: [0.6, 1.4], half [1.5, 0.4, 1.5] -> vol 7.2 (encloses B, C, D)
    // Global rule excludes A (encloses C) and E (encloses B, C, D), so B must always win.
    let entries = [
        box_entry("box.a", 1.0, 0.5, 0.5, 0.5),
        box_entry("box.b", 0.75, 0.05, 2.0, 2.0),
        box_entry("box.c", 1.05, 0.05, 0.05, 0.05),
        box_entry("box.d", 1.25, 0.05, 0.4, 0.4),
        box_entry("box.e", 1.0, 0.4, 1.5, 1.5),
    ];
    let cockpit = cycle_cockpit();
    let pos = cockpit.at_rest();
    let b_id = cockpit.find("box.b").unwrap();

    // All 6 permutations of the core 3-box cycle [A, B, C].
    let perms = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    let ray = ray_to(0.0, 1.0, 0.0);
    for perm in perms {
        let body = perm
            .iter()
            .map(|&i| entries[i].as_str())
            .collect::<Vec<_>>()
            .join(",");
        let json = format!(r#"{{"schema_version":1,"controls":[{body}]}}"#);
        let scene = CockpitScene::from_json(&json, &cockpit).unwrap();
        let mut poses = PoseBuffer::default();
        scene.evaluate(&pos, &Default::default(), &mut poses);
        let hit = scene.pick(ray, &pos, &poses).unwrap();
        assert_eq!(hit.control, b_id, "permutation {perm:?} picked wrong box");
        assert!((hit.distance_m - 0.7).abs() < 1e-9);
    }

    // 20 deterministic shuffles across all 5 boxes.
    let mut order = [0_usize, 1, 2, 3, 4];
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    for trial in 0..20 {
        for i in (1..order.len()).rev() {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = (seed as usize) % (i + 1);
            order.swap(i, j);
        }
        let body = order
            .iter()
            .map(|&i| entries[i].as_str())
            .collect::<Vec<_>>()
            .join(",");
        let json = format!(r#"{{"schema_version":1,"controls":[{body}]}}"#);
        let scene = CockpitScene::from_json(&json, &cockpit).unwrap();
        let mut poses = PoseBuffer::default();
        scene.evaluate(&pos, &Default::default(), &mut poses);
        let hit = scene.pick(ray, &pos, &poses).unwrap();
        assert_eq!(
            hit.control, b_id,
            "shuffle {trial} ({order:?}) picked wrong box"
        );
        assert!((hit.distance_m - 0.7).abs() < 1e-9);
    }
}

fn wheel_cockpit() -> Cockpit {
    Cockpit {
        panels: vec![Panel {
            id: "flight".to_owned(),
            title: "Flight".to_owned(),
            controls: vec![
                ctrl(
                    "ctl.wheel",
                    ControlKind::Wheel,
                    range_of(-1.0, 1.0, "norm", Vec::new()),
                    None,
                ),
                ctrl(
                    "btn.horn",
                    ControlKind::Button,
                    detents_2("OFF", "PUSH", true, 0),
                    None,
                ),
                ctrl(
                    "sw.behind",
                    ControlKind::Toggle,
                    detents_2("OFF", "ON", false, 0),
                    None,
                ),
            ],
            indicators: Vec::new(),
        }],
    }
}

fn wheel_manifest(split_into_three: bool) -> String {
    let wheel_touch = if split_into_three {
        // Left horn, right horn, and lower hub/crossbar; open middle around (0, 1.0, 0.04).
        r#"[
          {"prims":["/R/Wheel/HornL"],"centre":[-0.14,1.0,0.02],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.03,0.025,0.08]},
          {"prims":["/R/Wheel/HornR"],"centre":[0.14,1.0,0.02],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.03,0.025,0.08]},
          {"prims":["/R/Wheel/Hub"],"centre":[0.0,1.0,-0.04],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.11,0.025,0.025]}
        ]"#
    } else {
        // Single enclosing box spanning the open middle.
        r#"[
          {"prims":["/R/Wheel/Hub"],"centre":[0.0,1.0,0.02],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.17,0.025,0.09]}
        ]"#
    };
    format!(
        r#"{{"schema_version":1,"controls":[
          {{"id":"ctl.wheel","prims":{{"moving":["/R/Wheel/HornL","/R/Wheel/HornR","/R/Wheel/Hub"],"follow":[]}},
            "touch":{wheel_touch},
            "motion":[{{"type":"turn","origin":[0.0,1.0,0.0],"axis":[0,1,0],"travel":{{"least":-1.0,"most":1.0}}}}]}},
          {{"id":"btn.horn","prims":{{"moving":["/R/HornBtn"],"follow":[]}},
            "touch":[{{"prims":["/R/HornBtn"],"centre":[-0.14,0.97,0.08],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.012,0.015,0.012]}}],
            "motion":[{{"type":"slide","origin":[-0.14,0.97,0.08],"axis":[0,1,0],"travel":{{"OFF":0.0,"PUSH":0.004}}}}],
            "carried_by":["ctl.wheel"]}},
          {{"id":"sw.behind","prims":{{"moving":["/R/BehindSw"],"follow":[]}},
            "touch":[{{"prims":["/R/BehindSw"],"centre":[0.0,1.3,0.04],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.015,0.015]}}],
            "motion":[{{"type":"turn","origin":[0.0,1.31,0.04],"axis":[1,0,0],"travel":{{"OFF":0.0,"ON":0.5}}}}]}}
        ]}}"#
    )
}

#[test]
fn multi_box_wheel_exposes_horn_button_and_switch_behind_open_middle() {
    let cockpit = wheel_cockpit();
    let wheel = cockpit.find("ctl.wheel").unwrap();
    let horn = cockpit.find("btn.horn").unwrap();
    let behind = cockpit.find("sw.behind").unwrap();

    // First verify the single-box control case hides the switch behind the open middle.
    let wall_scene = CockpitScene::from_json(&wheel_manifest(false), &cockpit).unwrap();
    let mut pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    wall_scene.evaluate(&pos, &Default::default(), &mut poses);
    let wall_hit = wall_scene
        .pick(ray_to(0.0, 1.0, 0.04), &pos, &poses)
        .unwrap();
    assert_eq!(wall_hit.control, wheel);

    // Split into 3 solid limb boxes: hub, left horn, right horn.
    let scene = CockpitScene::from_json(&wheel_manifest(true), &cockpit).unwrap();
    scene.evaluate(&pos, &Default::default(), &mut poses);

    // All three limb boxes hit the wheel.
    for (x, z) in [(-0.14, 0.0), (0.14, 0.0), (0.0, -0.04)] {
        let hit = scene.pick(ray_to(x, 1.0, z), &pos, &poses).unwrap();
        assert_eq!(hit.control, wheel);
    }

    // Button protruding out of the left horn hits the button, not the wheel.
    let btn_hit = scene.pick(ray_to(-0.14, 1.0, 0.08), &pos, &poses).unwrap();
    assert_eq!(btn_hit.control, horn);

    // Ray through the open middle reaches the switch behind the wheel.
    let mid_hit = scene.pick(ray_to(0.0, 1.0, 0.04), &pos, &poses).unwrap();
    assert_eq!(mid_hit.control, behind);

    // Rotating the wheel by +0.5 rad about +Y carries the horn button with it.
    cockpit.work(&mut pos, wheel, ControlWork::To(0.5)).unwrap();
    scene.evaluate(&pos, &Default::default(), &mut poses);
    let angle = 0.5_f64;
    let bx = -0.14_f64;
    let bz = 0.08_f64;
    let rot_x = bx * angle.cos() + bz * angle.sin();
    let rot_z = -bx * angle.sin() + bz * angle.cos();
    let moved_hit = scene
        .pick(
            Ray {
                origin: DVec3::new(rot_x, 0.0, rot_z),
                direction: DVec3::new(0.0, 1.0, 0.0),
            },
            &pos,
            &poses,
        )
        .unwrap();
    assert_eq!(moved_hit.control, horn);
}

#[test]
fn closed_cover_and_wire_guards_block_and_open_guards_expose() {
    let cockpit = Cockpit {
        panels: vec![Panel {
            id: "guards".to_owned(),
            title: "Guards".to_owned(),
            controls: vec![
                ctrl(
                    "sw.cover",
                    ControlKind::Toggle,
                    detents_2("OFF", "ON", false, 0),
                    guard_of(GuardKind::Cover, true),
                ),
                ctrl(
                    "sw.wire",
                    ControlKind::Toggle,
                    detents_2("OFF", "ON", false, 0),
                    guard_of(GuardKind::Wire, false),
                ),
                ctrl("sw.blank", ControlKind::Opening, Travel::Fixed, None),
            ],
            indicators: Vec::new(),
        }],
    };
    let manifest = r#"{"schema_version":1,"controls":[
      {"id":"sw.cover","prims":{"moving":["/R/C/Bat"],"follow":[]},
       "touch":[{"prims":["/R/C/Bat"],"centre":[0.0,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],
       "motion":[{"type":"turn","origin":[0.0,1.01,0.0],"axis":[1,0,0],"travel":{"OFF":0.0,"ON":0.5}}],
       "guard":{"kind":"cover","prims":["/R/C/Cover"],
         "motion":{"type":"turn","origin":[0.0,1.0,0.02],"axis":[1,0,0],"travel":{"shut":0.0,"open":-1.5707963267948966}},
         "touch":{"prims":["/R/C/Cover"],"centre":[0.0,0.99,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.005,0.015]}}},
      {"id":"sw.wire","prims":{"moving":["/R/W/Bat"],"follow":[]},
       "touch":[{"prims":["/R/W/Bat"],"centre":[0.2,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],
       "motion":[{"type":"turn","origin":[0.2,1.01,0.0],"axis":[1,0,0],"travel":{"OFF":0.0,"ON":0.5}}],
       "guard":{"kind":"wire","prims":["/R/W/Wire"],
         "motion":{"type":"turn","origin":[0.2,1.0,0.02],"axis":[1,0,0],"travel":{"shut":0.0,"open":-1.5707963267948966}},
         "touch":{"prims":["/R/W/Wire"],"centre":[0.2,0.99,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.015,0.005,0.015]}}},
      {"id":"sw.blank","prims":{"moving":[],"follow":[]},
       "touch":[{"prims":[],"centre":[0.4,1.0,0.0],"axes":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.01,0.01,0.01]}],
       "motion":[]}
    ]}"#;
    let scene = CockpitScene::from_json(manifest, &cockpit).unwrap();
    let mut pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    scene.evaluate(&pos, &Default::default(), &mut poses);

    for (name, x) in [("sw.cover", 0.0), ("sw.wire", 0.2)] {
        let id = cockpit.find(name).unwrap();
        let shut = scene.pick(ray_to(x, 1.0, 0.0), &pos, &poses).unwrap();
        assert_eq!((shut.control, shut.target), (id, HitTarget::Guard));

        cockpit
            .work(&mut pos, id, ControlWork::Guard { open: true })
            .unwrap();
        scene.evaluate(&pos, &Default::default(), &mut poses);
        let open = scene.pick(ray_to(x, 1.0, 0.0), &pos, &poses).unwrap();
        assert_eq!((open.control, open.target), (id, HitTarget::Control));
    }

    let blank = cockpit.find("sw.blank").unwrap();
    let blank_hit = scene.pick(ray_to(0.4, 1.0, 0.0), &pos, &poses).unwrap();
    assert_eq!(
        (blank_hit.control, blank_hit.target),
        (blank, HitTarget::Control)
    );
}
