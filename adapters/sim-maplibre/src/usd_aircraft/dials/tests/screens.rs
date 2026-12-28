//! Dials, placards and live screens in one panel, whichever of them a model has.

use super::super::super::{EmbeddedUsdResolver, loader};
use super::super::live_place;
use super::{FACE_PX, PartRole, PartSurface, UsdAircraftAsset};
use crate::MapAdapterError;

/// A dial of the package's instrument pack, in the slot that prints it.
const DIAL: &str = "Panel/top_left/airspeed";
const PLACARD: &str = "Panel/Placards/Registration";
const SCREEN: &str = "Panel/main_display/print";

/// A quad facing aft, as the panels are modelled: uv (0, 0) at its top left.
fn quad(path: &str, column: f64, attributes: &str) -> String {
    let (above, name) = path.rsplit_once('/').unwrap();
    let scopes = above.split('/').count();
    let open: String = above
        .split('/')
        .map(|scope| format!("def Scope \"{scope}\" {{ "))
        .collect();
    let [left, right] = [column, column + 0.09];
    format!(
        r#"{open}def Mesh "{name}" {{
    custom token sim:partRole = "display_surface"
    {attributes}
    uniform token subdivisionScheme = "none"
    int[] faceVertexCounts = [4]
    int[] faceVertexIndices = [0, 1, 2, 3]
    point3f[] points = [({left}, 0, 0), ({right}, 0, 0), ({right}, 0, 0.09), ({left}, 0, 0.09)]
    normal3f[] normals = [(0, -1, 0), (0, -1, 0), (0, -1, 0), (0, -1, 0)]
    texCoord2f[] primvars:st = [(0, 1), (1, 1), (1, 0), (0, 0)]
}} {}"#,
        "} ".repeat(scopes)
    )
}

fn dial() -> String {
    quad(DIAL, 0.0, "")
}

fn placard() -> String {
    quad(PLACARD, 0.1, "custom string sim:placard = \"N12345\"")
}

fn screen(path: &str, [width, height]: [u32; 2]) -> String {
    let size = format!("custom int2 sim:liveScreen = ({width}, {height})");
    quad(path, 0.2, &size)
}

/// The aircraft that `quads` make up, in a package with an instrument pack or in none.
fn aircraft(quads: &[String], packed: bool) -> Result<UsdAircraftAsset, MapAdapterError> {
    let layer = |body: &str| {
        format!(
            "#usda 1.0\n(\n    defaultPrim = \"Plane\"\n    metersPerUnit = 1\n    upAxis = \"Z\"\n{body}"
        )
    };
    let names: Vec<_> = (0..quads.len())
        .map(|at| format!("quad{at}.usda"))
        .collect();
    let under: String = names.iter().map(|name| format!("@{name}@, ")).collect();
    let root = layer(&format!(
        "    subLayers = [{under}]\n)\ndef Xform \"Plane\" {{}}\n"
    ));
    let mut resolver = EmbeddedUsdResolver::default();
    resolver.insert("plane.usda", root.into_bytes().into());
    for (name, quad) in names.iter().zip(quads) {
        let text = layer(&format!(")\nover \"Plane\" {{ {quad} }}\n"));
        resolver.insert(name, text.into_bytes().into());
    }
    let package = sim_pack::builtin_c172s_package().unwrap();
    assert!(package.instrument_pack().is_some());
    loader::load_aircraft("plane.usda", resolver, None, packed.then_some(&package))
}

/// The surface of the only part at `path`.
fn surface(asset: &UsdAircraftAsset, path: &str) -> PartSurface {
    let mut found = asset
        .parts()
        .iter()
        .filter(|part| part.prim_path == format!("/Plane/{path}"));
    let part = found.next().unwrap_or_else(|| panic!("no part {path}"));
    assert!(found.next().is_none());
    part.surface
}

/// Where the atlas holds each face of the live screens.
fn screen_faces(asset: &UsdAircraftAsset) -> Vec<[f32; 4]> {
    let lit = asset.parts().iter().filter_map(|part| match part.surface {
        PartSurface::Screen { uv_rect } => Some(uv_rect),
        _ => None,
    });
    lit.collect()
}

/// The brightest byte of the atlas within `uv_rect`, printed colour only.
fn brightest(asset: &UsdAircraftAsset, [u, v, du, dv]: [f32; 4]) -> u8 {
    let atlas = asset.display_atlas().unwrap();
    let (width, height) = atlas.size();
    let span = |at: f32, extent: f32, side: u32| {
        let px = |at: f32| (at * side as f32).round() as usize;
        px(at)..px(at + extent)
    };
    let rows = span(v, dv, height)
        .flat_map(|y| span(u, du, width).map(move |x| (y * width as usize + x) * 4));
    let level = &atlas.levels()[0];
    rows.flat_map(|at| &level[at..at + 3])
        .copied()
        .max()
        .unwrap()
}

fn apart(a: [f32; 4], b: [f32; 4]) -> bool {
    let clear = |from: f32, extent: f32, other: f32| from + extent <= other + 1e-6;
    (0..2).any(|axis| clear(a[axis], a[axis + 2], b[axis]) || clear(b[axis], b[axis + 2], a[axis]))
}

#[test]
fn a_live_screen_stands_beside_a_dial_and_a_placard() {
    let size = [1280, 768];
    let asset = aircraft(&[dial(), placard(), screen(SCREEN, size)], true).unwrap();
    assert_eq!(
        asset.live_screens().collect::<Vec<_>>(),
        [("main_display", size)]
    );
    let hands = asset
        .parts()
        .iter()
        .filter(|part| part.role == PartRole::InstrumentNeedle);
    assert!(hands.count() > 0, "the dial has no hand");
    let faces = screen_faces(&asset);
    assert_eq!(faces.len(), 4);
    let mut places = faces.clone();
    for path in [DIAL, PLACARD] {
        let PartSurface::Display { uv_rect, .. } = surface(&asset, path) else {
            panic!("{path} is not printed");
        };
        assert!(brightest(&asset, uv_rect) > 128, "{path} is blank");
        places.push(uv_rect);
    }
    // Lit by nobody, a screen is black glass; and no picture lies over another.
    for (at, face) in faces.iter().enumerate() {
        assert_eq!(brightest(&asset, *face), 0);
        assert!(places[at + 1..].iter().all(|other| apart(*face, *other)));
    }
}

#[test]
fn a_panel_without_dials_takes_what_it_has_from_the_package() {
    let asset = aircraft(&[placard(), screen(SCREEN, [600, 300])], true).unwrap();
    assert!(matches!(
        surface(&asset, PLACARD),
        PartSurface::Display { .. }
    ));
    assert_eq!(screen_faces(&asset).len(), 1);

    // A screen alone costs what it costs in a package that has no dials.
    let quads = [screen(SCREEN, [600, 300])];
    let [packed, alone] = [true, false].map(|packed| aircraft(&quads, packed).unwrap());
    assert_eq!(packed.display_atlas(), alone.display_atlas());
    let [packed_parts, alone_parts] = [&packed, &alone].map(|asset| format!("{:?}", asset.parts()));
    assert_eq!(packed_parts, alone_parts);
    assert_eq!(packed.display_atlas().unwrap().size(), (FACE_PX, FACE_PX));
}

#[test]
fn dials_print_the_same_with_and_without_a_screen_beside_them() {
    let printed = |quads: &[String]| {
        let asset = aircraft(quads, true).unwrap();
        let PartSurface::Display {
            uv_rect: [u, v, du, dv],
            ..
        } = surface(&asset, DIAL)
        else {
            panic!("the dial is not printed");
        };
        let atlas = asset.display_atlas().unwrap();
        let (width, height) = atlas.size();
        let [x, y] = [u * width as f32, v * height as f32].map(|at| at.round() as usize);
        let [w, h] = [du * width as f32, dv * height as f32].map(|at| at.round() as usize);
        let level = &atlas.levels()[0];
        let rows = (y..y + h).map(|row| (row * width as usize + x) * 4);
        rows.flat_map(|at| level[at..at + w * 4].to_vec())
            .collect::<Vec<u8>>()
    };
    assert_eq!(
        printed(&[dial(), placard()]),
        printed(&[dial(), placard(), screen(SCREEN, [1280, 768])])
    );
}

#[test]
fn screens_beyond_what_one_texture_holds_are_refused() {
    let quads = [dial(), screen(SCREEN, [7360, 7360])];
    let refused = aircraft(&quads, true).unwrap_err();
    assert!(refused.to_string().contains("main_display"), "{refused}");
}

#[test]
fn a_screen_of_a_modelled_unit_is_named_after_the_unit() {
    let size = [1280, 768];
    let quads = [
        dial(),
        screen("Panel/Avionics/MainDisplay/Screen", size),
        screen("Panel/Avionics/Navigator/Screen", [600, 280]),
        screen("Panel/Displays/pfd_left/print", [480, 300]),
    ];
    let asset = aircraft(&quads, true).unwrap();
    assert_eq!(
        asset.live_screens().collect::<Vec<_>>(),
        [
            ("main_display", size),
            ("navigator", [600, 280]),
            ("pfd_left", [480, 300]),
        ]
    );
    // Its faces lie side by side, each of them named after the screen, and cover the quad.
    let faces = asset.parts().iter().filter_map(live_place);
    let mut faces: Vec<_> = faces.map(|(name, _)| name.into_owned()).collect();
    faces.sort();
    assert_eq!(
        faces,
        [
            "main_display_0_0",
            "main_display_0_1",
            "main_display_1_0",
            "main_display_1_1",
            "navigator_0_0",
            "pfd_left_0_0",
        ]
    );
    let corners: Vec<_> = asset.live_screen_corners("main_display").collect();
    assert_eq!(corners.len(), 16);
    let across = corners.iter().map(|at| at.x);
    let [left, right] = [
        across.clone().fold(1.0, f64::min),
        across.fold(0.0, f64::max),
    ];
    assert!((left - 0.2).abs() < 1e-6 && (right - 0.29).abs() < 1e-6);
    let tiles = asset
        .live_screen_faces("main_display")
        .map(|(_, tile)| tile);
    assert_eq!(tiles.collect::<Vec<_>>(), [[0, 0], [1, 0], [0, 1], [1, 1]]);
}

#[test]
fn one_name_stands_for_one_size() {
    let two = |second| {
        let quads = [
            screen("Panel/Left/MainDisplay/Screen", [600, 280]),
            screen("Panel/main_display/print", second),
        ];
        aircraft(&quads, true)
    };
    assert_eq!(screen_faces(&two([600, 280]).unwrap()).len(), 2);
    let refused = two([600, 300]).unwrap_err().to_string();
    assert!(refused.contains("another size"), "{refused}");
}
