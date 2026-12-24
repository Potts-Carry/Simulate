use flightbag_core::waypoints::{
    KIND_AIRPORT, KIND_HELIPORT, KIND_VOR, SIMWPT02_MAGIC, SIMWPT02_VERSION,
};

use super::*;
use crate::navdata::NavdataCycleWindow;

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

fn ident(store: &NavdataStore, point: (f64, f64), now_utc_s: f64) -> Option<String> {
    store
        .nearest_airport(&PlanetaryReference::earth_wgs84_egm96(), point, now_utc_s)
        .map(|airport| airport.ident)
}

#[test]
fn the_nearest_airport_is_found_without_any_plan() {
    let store = NavdataStore::default();
    assert_eq!(ident(&store, KEWR, NOW).as_deref(), Some("KEWR"));
    assert_eq!(
        ident(&store, (39.1295, -75.4660), NOW).as_deref(),
        Some("KDOV")
    );
}

#[test]
fn a_small_field_of_the_data_pack_is_nearer_than_a_big_one() {
    let (lat_deg, lon_deg) = KEWR;
    let strip = (lat_deg + 0.03, lon_deg);
    let store = store(&[
        ("9ZZ9", KIND_AIRPORT, strip.0, strip.1),
        ("ZZH", KIND_HELIPORT, strip.0, strip.1 + 0.001),
        ("ZZV", KIND_VOR, strip.0, strip.1 + 0.001),
    ]);
    let landed = (strip.0, strip.1 + 0.001);
    assert_eq!(ident(&store, landed, NOW).as_deref(), Some("9ZZ9"));
    // The pack is not valid any more.
    assert_eq!(ident(&store, landed, 3.0 * NOW).as_deref(), Some("KEWR"));
}

#[test]
fn an_airport_across_the_date_line_is_near() {
    let store = store(&[("9ZZ9", KIND_AIRPORT, -40.0, -179.95)]);
    assert_eq!(ident(&store, (-40.0, 179.95), NOW).as_deref(), Some("9ZZ9"));
}

#[test]
fn no_airport_is_near_in_mid_ocean_or_for_an_unknown_position() {
    let store = store(&[("9ZZ9", KIND_AIRPORT, 40.0, -74.0)]);
    assert_eq!(ident(&store, (35.0, -40.0), NOW), None);
    assert_eq!(ident(&store, (f64::NAN, -74.0), NOW), None);
}
