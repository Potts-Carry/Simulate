//! The keys and knobs that avionics may bring, where the package places them.

use std::collections::BTreeMap;

use serde_json::Value;
use sim_aircraft_systems::{Cockpit, Control, ControlKind, Detent, Panel, Travel};
use sim_cockpit_3d::{CockpitScene, PoseBuffer, Ray};

use super::*;

/// Every control of the file: its entry by its name.
fn entries() -> (String, BTreeMap<String, Value>) {
    let package = builtin_longitude_package().unwrap();
    let json = package.asset("cockpit/controls.json").unwrap();
    let json = std::str::from_utf8(json).unwrap().to_owned();
    let file: Value = serde_json::from_str(&json).unwrap();
    let listed = file["controls"].as_array().unwrap();
    let entries: BTreeMap<_, _> = listed
        .iter()
        .map(|entry| (entry["id"].as_str().unwrap().to_owned(), entry.clone()))
        .collect();
    assert_eq!(entries.len(), listed.len(), "a name stands twice");
    (json, entries)
}

/// A cockpit whose avionics bring all of `entries`.
fn cockpit(entries: &BTreeMap<String, Value>) -> Cockpit {
    let control = |(id, entry): (&String, &Value)| {
        let turns = entry["motion"][0]["travel"].get("step").is_some();
        let places = [("out", false), ("in", true)].map(|(name, springs_back)| Detent {
            name: name.to_owned(),
            springs_back,
        });
        Control {
            id: id.clone(),
            label: id.clone(),
            kind: if turns {
                ControlKind::Knob
            } else {
                ControlKind::Button
            },
            travel: if turns {
                Travel::Endless
            } else {
                Travel::Detents {
                    places: places.into(),
                    rest: 0,
                }
            },
            guard: None,
            lamps: Vec::new(),
            role: None,
            source: "test".to_owned(),
        }
    };
    Cockpit {
        panels: vec![Panel {
            id: "avionics".to_owned(),
            controls: entries.iter().map(control).collect(),
            ..Panel::default()
        }],
    }
}

fn point(value: &Value) -> DVec3 {
    let [x, y, z] = [0, 1, 2].map(|i| value[i].as_f64().unwrap());
    DVec3::new(x, y, z)
}

/// The eye of the pilot on the side of `at`, in the axes of the model.
fn pilot_beside(at: DVec3) -> DVec3 {
    let eye = eye_frd_m();
    let side = if at.x > 0.0 { -eye.y } else { eye.y };
    DVec3::new(side, eye.x, -eye.z)
}

/// The front of the middle of each control with a place, or, on the outer ring of a double
/// knob, of the point beside the inner one that is nearer to its pilot; and the direction out
/// of the panel.
fn fronts(entries: &BTreeMap<String, Value>) -> Vec<(&str, DVec3, DVec3)> {
    let with_place = entries
        .iter()
        .filter(|(_, entry)| entry.get("touch").is_some());
    with_place
        .map(|(id, entry)| {
            let touch = &entry["touch"][0];
            let half = point(&touch["half"]);
            let out = point(&touch["axes"][2]);
            let middle = point(&touch["centre"]) + out * half.z;
            let aside = if id.ends_with("_outer") { 0.8 } else { 0.0 };
            let nearer = (pilot_beside(middle).x - middle.x).signum();
            let front = middle + DVec3::X * half.x * aside * nearer;
            (id.as_str(), front, out)
        })
        .collect()
}

#[test]
fn a_hand_reaches_each_key_and_knob_and_no_other_in_its_place() {
    let (json, entries) = entries();
    let cockpit = cockpit(&entries);
    let scene = CockpitScene::from_json(&json, &cockpit).unwrap();
    let positions = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    scene.evaluate(&positions, &Default::default(), &mut poses);
    for (id, front, out) in fronts(&entries) {
        // From straight ahead, and from the eye of the pilot on that side.
        let seen_from = [front + out * 0.3, pilot_beside(front)];
        for origin in seen_from {
            let ray = Ray {
                origin,
                direction: front - origin,
            };
            let hit = scene.pick(ray, &positions, &poses).map(|hit| hit.control);
            assert_eq!(hit, cockpit.find(id), "{id} from {origin}");
        }
    }
    let mut all = entries.keys().map(|id| cockpit.find(id).unwrap());
    assert!(all.all(|id| scene.reaches(id)));
}

#[test]
fn what_moves_is_drawn_and_a_key_stands_on_its_picture_where_the_notes_say() {
    let notes = include_str!("../../../../../../vehicles/longitude/design/visual.md");
    let (_, entries) = entries();
    let asset = longitude_shared().unwrap();
    for entry in entries.values() {
        for path in entry["prims"]["moving"].as_array().into_iter().flatten() {
            let folder = format!("{}/", path.as_str().unwrap());
            let mut parts = asset.parts().iter();
            assert!(parts.any(|p| p.prim_path.starts_with(&folder)), "{folder}");
        }
    }
    for (id, front, out) in fronts(&entries) {
        let (unit, name) = id.split_once('.').unwrap();
        assert!(
            notes.contains(&format!("`{name}`")),
            "{id} is not in the notes"
        );
        let turns = entries[id]["motion"][0]["travel"].get("step").is_some();
        let tilts = entries[id]["motion"][0]["type"] == "turn";
        if turns || tilts || unit == "standby" {
            continue;
        }
        let glass = glass_of(&asset, unit).unwrap();
        let sight = Ray {
            origin: front,
            direction: -out,
        };
        let hit = glass.met_by(sight).unwrap();
        assert!(hit.on_picture() && hit.distance_m > 0.0, "{id}");
        let screen = asset.live_screens().find(|(screen, _)| *screen == unit);
        let size = screen.unwrap().1;
        let at = [0, 1].map(|i| hit.at[i] * f64::from(size[i]));
        let row = notes
            .lines()
            .find_map(|line| line.strip_prefix(&format!("| `{name}` | ")));
        let noted = row.unwrap().split(" |").next().unwrap().split(", ");
        // The model keeps places to 0.1 mm, most of a pixel.
        for (noted, at) in noted.zip(at) {
            let noted: f64 = noted.parse().unwrap();
            assert!((noted - at).abs() < 1.5, "{id} is at {at}, not {noted}");
        }
    }
}

#[test]
fn without_avionics_no_control_is_left() {
    let (json, entries) = entries();
    let scene = CockpitScene::from_json(&json, &Cockpit::default()).unwrap();
    assert_eq!(scene.control_count(), 0);
    assert_eq!(scene.left_out().len(), entries.len());
}
