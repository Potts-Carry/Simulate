//! The cabin of an aircraft that a program brings along, with live screens in it.

use std::path::Path;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sim_cockpit_3d::CONTROLS_ASSET_PATH;
use sim_core::ControlWork;

use super::cockpit_screens::{Deck, draw, green, quads, seated_in};
use super::*;
use crate::tests::one_bus::hangar::Package;
use crate::tests::one_bus::{FLAP_BREAKER, OneBusMaker};

mod unit;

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

/// A copy of the C172P package with a live screen before its printed instruments.
fn package_with_a_screen(test: &str) -> Package {
    package_with(test, SCREEN)
}

/// A copy of the C172P package with `parts` before its printed instruments.
fn package_with(test: &str, parts: &str) -> Package {
    let package = Package::new(test);
    let folder = package.folder().join(&package.id);
    let model = std::fs::read_to_string(folder.join(MODEL)).unwrap();
    let (inside, _) = model.rsplit_once('}').unwrap();
    let model = format!("{inside}{parts}");
    std::fs::write(folder.join(MODEL), &model).unwrap();
    vouch_for(&folder.join("syspack.json"), MODEL, model.as_bytes());
    package
}

/// Has a breaker of the package carry the screen: pulled, it takes that three metres aside.
/// The path is that of the parent, since the drawing cuts a screen into faces of other names.
fn hang_screen_on_breaker(package: &Package) {
    let controls = json!({ "schema_version": 1, "controls": [{
        "id": FLAP_BREAKER,
        "prims": { "moving": ["/C172/Displays"] },
        "motion": [{
            "type": "slide",
            "origin": [0, 0, 0],
            "axis": [-1, 0, 0],
            "travel": { "in": 0, "out": 3 },
        }],
    }]});
    place_controls(package, &controls);
}

/// Gives the package these `controls` for its cockpit.
fn place_controls(package: &Package, controls: &Value) {
    let folder = package.folder().join(&package.id);
    let controls = serde_json::to_vec(controls).unwrap();
    let file = folder.join(CONTROLS_ASSET_PATH);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, &controls).unwrap();
    vouch_for(&folder.join("syspack.json"), CONTROLS_ASSET_PATH, &controls);
}

/// Writes in the manifest what the changed `asset` is.
fn vouch_for(manifest: &Path, asset: &str, content: &[u8]) {
    let written = std::fs::read(manifest).unwrap();
    let mut value: Value = serde_json::from_slice(&written).unwrap();
    let hash = Sha256::digest(content);
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    value["assets"][asset] = json!({ "sha256": hash, "size_bytes": content.len() });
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

#[test]
fn a_picture_of_the_bench_shows_a_control_where_the_crew_moved_it() {
    let package = package_with_a_screen("moved");
    hang_screen_on_breaker(&package);
    let equipment = Equipment::default()
        .with_package_dir(package.folder())
        .with_systems(Rc::new(OneBusMaker::of(&package.id)));
    let Some((mut bench, _)) = seated_in(&package.id, equipment) else {
        return;
    };
    assert!(bench.flight.cockpit_3d_scene().is_some());
    let mut lit_with_breaker = |detent| {
        assert!(bench.work(FLAP_BREAKER, ControlWork::ToDetent(detent)));
        draw(&mut bench, 3);
        green(&bench)
    };
    let (home, aside, back) = (
        lit_with_breaker(1),
        lit_with_breaker(0),
        lit_with_breaker(1),
    );
    assert!(home > aside + 5_000, "{home} pixels, {aside} moved aside");
    assert!(back > aside + 5_000, "{back} pixels, {aside} moved aside");
}
