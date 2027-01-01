use super::{ctrl, detents_2};
use crate::{Cockpit3dError, CockpitScene};
use sim_aircraft_systems::{Cockpit, ControlKind, Panel};

/// A cockpit with one key, `radio.one`, and a manifest that places it and has these `lamps`.
fn scene_with(lamps: &str) -> Result<CockpitScene, Cockpit3dError> {
    let push = detents_2("out", "in", true, 0);
    let cockpit = Cockpit {
        panels: vec![Panel {
            id: "radio".to_owned(),
            title: "Radio".to_owned(),
            controls: vec![ctrl("radio.one", ControlKind::Button, push, None)],
            indicators: Vec::new(),
        }],
    };
    let manifest =
        format!(r#"{{"schema_version":1,"controls":[{{"id":"radio.one"}}],"lamps":{lamps}}}"#);
    CockpitScene::from_json(&manifest, &cockpit)
}

/// A lamp is called as the key beside it is, one has two parts, and one stands on no key.
#[test]
fn the_parts_of_every_lamp_are_named() {
    let scene = scene_with(
        r#"[{"id":"radio.one","prims":["/R/One"]},
            {"id":"radio.two","prims":["/R/TwoLeft","/R/TwoRight"]},
            {"id":"beacon.outer","prims":["/B/Outer"]}]"#,
    );
    let scene = scene.unwrap();
    let parts = ["/R/One", "/R/TwoLeft", "/R/TwoRight", "/B/Outer"];
    assert_eq!(scene.lamp_prims(), parts);
    let names = ["radio.one", "radio.two", "radio.two", "beacon.outer"];
    assert_eq!(scene.lamp_names(), names);
    // They are lit, not moved.
    assert!(scene.prim_paths().is_empty());
    assert_eq!(scene.control_count(), 1);
}

#[test]
fn a_manifest_need_not_have_any() {
    let scene = scene_with("[]").unwrap();
    assert!(scene.lamp_prims().is_empty() && scene.lamp_names().is_empty());
}

#[test]
fn two_lamps_have_neither_one_name_nor_one_part() {
    let twice = r#"[{"id":"radio.one","prims":["/R/One"]},{"id":"radio.one","prims":["/R/Two"]}]"#;
    let refused = scene_with(twice).unwrap_err();
    let named = |id: &String| id == "radio.one";
    assert!(
        matches!(&refused, Cockpit3dError::DuplicateLamp(id) if named(id)),
        "{refused}"
    );
    let shared = r#"[{"id":"radio.one","prims":["/R/One"]},{"id":"radio.two","prims":["/R/One"]}]"#;
    let refused = scene_with(shared).unwrap_err();
    assert!(
        matches!(&refused, Cockpit3dError::SharedLampPart { lamp, prim }
            if lamp == "radio.two" && prim == "/R/One"),
        "{refused}"
    );
}
