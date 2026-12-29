use flightbag_core::waypoints::{
    KIND_AIRPORT, KIND_FIX, KIND_VOR, SIMWPT02_MAGIC, SIMWPT02_VERSION,
};
use serde_json::Value;

use super::*;
use crate::navdata::style_layers::build_aero_style_layers_json;
use crate::navdata::{MapSymbologyScale, NavdataCycleWindow};

const NOW: f64 = 1_000.0;
const KEWR: (f64, f64) = (40.6925, -74.1687);

fn store(rows: &[(&str, u8, f64, f64)]) -> NavdataStore {
    let mut bytes = SIMWPT02_MAGIC.to_vec();
    bytes.extend(SIMWPT02_VERSION.to_le_bytes());
    bytes.extend((rows.len() as u32).to_le_bytes());
    for (ident, kind, lat_deg, lon_deg) in rows {
        let mut padded = [0_u8; 8];
        padded[..ident.len()].copy_from_slice(ident.as_bytes());
        bytes.extend(padded);
        bytes.extend([*kind, 0]);
        bytes.extend(b"NJ");
        bytes.extend(((lat_deg * 1e6).round() as i32).to_le_bytes());
        bytes.extend(((lon_deg * 1e6).round() as i32).to_le_bytes());
        bytes.extend([0; 12]);
    }
    let mut store = NavdataStore::default();
    let cycle = NavdataCycleWindow {
        airac_code: "2612".to_owned(),
        effective_date: String::new(),
        effective_from_utc_s: 0.0,
        effective_until_utc_s: 2.0 * NOW,
    };
    assert!(store.load_simwpt(&bytes, cycle));
    store
}

fn properties(
    planet: &PlanetaryReference,
    store: &NavdataStore,
    place: (f64, f64),
    ident: &str,
) -> Value {
    let json = store.selected_place_geojson(planet, place, ident, NOW);
    let mut root: Value = serde_json::from_str(&json).expect("valid GeoJSON");
    root["features"][0]["properties"].take()
}

fn on_earth(store: &NavdataStore, place: (f64, f64), ident: &str) -> Value {
    properties(
        &PlanetaryReference::earth_wgs84_egm96(),
        store,
        place,
        ident,
    )
}

#[test]
fn a_selected_fix_keeps_its_own_symbol_and_name() {
    // Another point is nearer, and another place far away has the same name.
    let store = store(&[
        ("GOLET", KIND_FIX, 40.0, -75.0),
        ("NEAR", KIND_FIX, 40.0001, -75.0),
        ("GOLET", KIND_FIX, 45.0, -75.0),
    ]);
    let shown = on_earth(&store, (40.0002, -75.0), "GOLET");
    assert_eq!(shown["sign"], "aero:selected:fix_wp_open");
    assert_eq!(shown["close_sign"], shown["sign"]);
    assert_eq!(shown["sign_name"], "GOLET");
    assert_eq!(shown["lat"], 40.0);
    assert!(render_aero_sprite_rgba("selected:fix_wp_open", 2.0).is_some());
}

#[test]
fn a_navaid_is_told_from_the_airport_of_another_name_beside_it() {
    let store = store(&[
        ("ZZA", KIND_AIRPORT, 40.0, -75.0),
        ("ZZV", KIND_VOR, 40.0, -75.0),
    ]);
    assert_eq!(
        on_earth(&store, (40.0, -75.0), "ZZV")["sign"],
        "aero:selected:nav_vor"
    );
}

#[test]
fn an_airport_is_shown_without_navdata_and_leaves_its_runways_in_sight_close_up() {
    let shown = on_earth(&NavdataStore::default(), KEWR, "KEWR");
    let sign = shown["sign"].as_str().unwrap_or_default();
    assert!(sign.starts_with("aero:selected:apt_xl_b"), "{sign}");
    assert_eq!(shown["map_aligned"], true);
    let close = shown["close_sign"].as_str().unwrap_or_default();
    assert!(close.starts_with("aero:selected:apt_ov_b"), "{close}");
    let offset = |name: &str| shown[name].as_f64().unwrap_or_default();
    assert!(offset("name_offset") > offset("close_name_offset"));
}

#[test]
fn a_spot_gets_a_dot_without_a_name_and_an_unknown_point_one_with_its_name() {
    let store = store(&[("GOLET", KIND_FIX, 40.0, -75.0)]);
    let spot = on_earth(&store, (40.0, -75.0), "");
    assert_eq!(spot["sign"], "aero:selected:spot");
    assert!(spot.get("sign_name").is_none());
    let unknown = on_earth(&store, (40.0, -75.0), "MYPLACE");
    assert_eq!(unknown["sign"], "aero:selected:spot");
    assert_eq!(unknown["sign_name"], "MYPLACE");
}

#[test]
fn a_site_of_another_body_keeps_its_symbol() {
    let shown = properties(
        &PlanetaryReference::moon_iau(),
        &NavdataStore::default(),
        (0.6741, 23.4730),
        "APOLLO11",
    );
    assert_eq!(shown["sign"], "aero:selected:site_planetary");
}

/// The positions in which the layer `id` writes a name, as the sides of the room that it needs there: left, right, top
/// and bottom.
fn name_positions(id: &str, size: f64) -> Vec<(String, [f64; 4])> {
    let json = build_aero_style_layers_json(1, "nav", None, true, MapSymbologyScale::default());
    let layers: Vec<Value> = serde_json::from_str(&json).expect("layers");
    let layer = layers.iter().find(|layer| layer["id"] == id).expect(id);
    let positions = layer["layout"]["text-variable-anchor-offset"]
        .as_array()
        .expect("positions");
    let padding = layer["layout"]["text-padding"].as_f64().expect("padding");
    positions
        .chunks(2)
        .map(|position| {
            let anchor = position[0].as_str().expect("anchor");
            let at = |axis: usize| position[1][axis].as_f64().expect("offset") * size;
            // The shortest names have three letters, which are at least two sizes wide.
            let side = |low: &str, high: &str, length: f64| {
                if anchor.contains(low) {
                    0.0
                } else if anchor.contains(high) {
                    -length
                } else {
                    -length / 2.0
                }
            };
            let left = at(0) + side("left", "right", 2.0 * size);
            let top = at(1) + side("top", "bottom", size);
            (
                anchor.to_owned(),
                [
                    left - padding,
                    left + 2.0 * size + padding,
                    top - padding,
                    top + size + padding,
                ],
            )
        })
        .collect()
}

#[test]
fn the_name_beside_a_symbol_gives_way_when_its_place_is_selected() {
    let store = store(&[("GOLET", KIND_FIX, 40.0, -75.0)]);
    let airport = on_earth(&NavdataStore::default(), KEWR, "KEWR");
    let fix = on_earth(&store, (40.0, -75.0), "GOLET");
    let close = build_aero_style_layers_json(3, "pick", None, false, MapSymbologyScale::default());
    let close: Vec<Value> = serde_json::from_str(&close).expect("layers");
    let room = close[1]["layout"]["icon-padding"].as_f64().expect("room");
    // The largest size of each name, which puts it farthest from its symbol.
    for (shown, layer, size) in [
        (&airport, "aero-airport-ident-major", 13.5),
        (&fix, "aero-navaid-fix-label", 10.2),
    ] {
        let name_offset = shown["close_name_offset"].as_f64().expect("offset");
        let claimed = name_offset.mul_add(NAME_SIZE, room - NAME_GAP);
        for (anchor, [left, right, top, bottom]) in name_positions(layer, size) {
            assert!(
                left < claimed && right > -claimed && top < claimed && bottom > -claimed,
                "{layer} at {anchor} is outside of the {claimed} points that the sign claims"
            );
        }
    }
}
