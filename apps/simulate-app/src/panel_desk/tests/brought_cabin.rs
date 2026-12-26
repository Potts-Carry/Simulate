//! The cabin of an aircraft that a program brings along, with live screens in it.

use std::path::Path;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::cockpit_screens::{Deck, draw, green, quads, seated_in};
use super::*;
use crate::tests::one_bus::hangar::Package;

/// The model of the package that the test changes.
const MODEL: &str = "usd/c172p_airframe.usda";
/// A screen before the left seat, whole in the window of a pilot who looks ahead.
const SCREEN: &str = r#"
    def Scope "Displays"
    {
        def Xform "pfd_left"
        {
            def Mesh "print" (
                prepend apiSchemas = ["MaterialBindingAPI"]
            )
            {
                custom token sim:partRole = "display_surface"
                rel material:binding = </C172/Materials/MatWhitePaint>
                custom int2 sim:liveScreen = (480, 300)
                uniform bool doubleSided = 1
                uniform token subdivisionScheme = "none"
                int[] faceVertexCounts = [3, 3]
                int[] faceVertexIndices = [0, 1, 2, 0, 2, 3]
                point3f[] points = [(-0.36, 0.48, 0.51), (-0.36, 0.48, 0.39), (-0.16, 0.48, 0.39), (-0.16, 0.48, 0.51)]
                normal3f[] normals = [(0, -1, 0), (0, -1, 0), (0, -1, 0), (0, -1, 0)] (
                    interpolation = "vertex"
                )
                texCoord2f[] primvars:st = [(0, 0), (0, 1), (1, 1), (1, 0)] (
                    interpolation = "vertex"
                )
            }
        }
    }
}
"#;

/// A copy of the C172P package with a live screen in place of the printed instruments.
fn package_with_a_screen(test: &str) -> Package {
    let package = Package::new(test);
    let folder = package.folder().join(&package.id);
    let model = std::fs::read_to_string(folder.join(MODEL)).unwrap();
    let (inside, _) = model.rsplit_once('}').unwrap();
    let model = format!("{inside}{SCREEN}");
    std::fs::write(folder.join(MODEL), &model).unwrap();
    vouch_for(&folder.join("syspack.json"), model.as_bytes());
    package
}

/// Writes in the manifest what the changed model is, and that no instruments are printed.
fn vouch_for(manifest: &Path, model: &[u8]) {
    let written = std::fs::read(manifest).unwrap();
    let mut value: Value = serde_json::from_slice(&written).unwrap();
    let hash = Sha256::digest(model);
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    value["assets"][MODEL] = json!({ "sha256": hash, "size_bytes": model.len() });
    value.as_object_mut().unwrap().remove("instrument_pack");
    std::fs::write(manifest, serde_json::to_vec(&value).unwrap()).unwrap();
}

fn seated(package: &Package) -> Option<(Bench, Rc<RefCell<Deck>>)> {
    let equipment = Equipment::default().with_package_dir(package.folder());
    seated_in(&package.id, equipment)
}

/// The instruments in the window without a screen to fly by.
fn docked(bench: &mut Bench, deck: &RefCell<Deck>) -> usize {
    deck.borrow_mut().dark = true;
    draw(bench, 2);
    deck.borrow_mut().dark = false;
    quads(bench)
}

#[test]
fn a_brought_aircraft_shows_its_cabin_with_the_lit_screens() {
    let package = package_with_a_screen("cabin");
    let Some((mut bench, deck)) = seated(&package) else {
        return;
    };
    let docked = docked(&mut bench, &deck);
    let dark = green(&bench);
    draw(&mut bench, 3);
    let lit = green(&bench);
    assert!(lit > dark + 5_000, "{lit} pixels, {dark} of a dark screen");
    assert!(quads(&bench) < docked, "the pilot reads the screen");
}

#[test]
fn a_pilot_who_sees_no_lit_screen_has_the_docked_instruments() {
    let package = package_with_a_screen("dock");
    let Some((mut bench, deck)) = seated(&package) else {
        return;
    };
    let docked = docked(&mut bench, &deck);
    let dark = green(&bench);
    let flies_by_something = |bench: &mut Bench, when: &str| {
        draw(bench, 25);
        let seen = green(bench) > dark + 5_000;
        let has_dock = quads(bench) == docked;
        assert!(seen || has_dock, "{when}: neither a screen nor the dock");
        has_dock
    };
    flies_by_something(&mut bench, "lit");

    // Every one of these begins in the middle of the flight, with the screen lit.
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    assert!(!rig.toggle_cockpit_interior());
    assert!(flies_by_something(&mut bench, "the cabin is hidden"));
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    assert!(rig.toggle_cockpit_interior());
    flies_by_something(&mut bench, "the cabin is back");

    deck.borrow_mut().stopped_at = Some(3);
    assert!(flies_by_something(&mut bench, "the avionics stopped"));
    deck.borrow_mut().stopped_at = None;
    flies_by_something(&mut bench, "the avionics go on");

    deck.borrow_mut().empty = true;
    assert!(flies_by_something(&mut bench, "no screen is handed over"));
    deck.borrow_mut().empty = false;
    flies_by_something(&mut bench, "the screen is back");
}
