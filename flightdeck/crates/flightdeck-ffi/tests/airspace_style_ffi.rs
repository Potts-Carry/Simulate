use std::slice;

use flightdeck_ffi::{
    FlightDeckAirspaceStyle, FlightDeckByteBuffer, flightdeck_airspace_style_layers_json,
    flightdeck_byte_buffer_free, flightdeck_map_airspace_layers_json,
    flightdeck_map_xr_style_json,
};

fn take_string(buf: FlightDeckByteBuffer) -> String {
    if buf.ptr.is_null() || buf.len == 0 {
        unsafe { flightdeck_byte_buffer_free(buf) };
        return String::new();
    }
    let out = unsafe { slice::from_raw_parts(buf.ptr, buf.len) }.to_vec();
    unsafe { flightdeck_byte_buffer_free(buf) };
    String::from_utf8(out).unwrap_or_default()
}

#[test]
fn map_airspace_layers_ffi_matches_ipad_legacy_abi_exactly() {
    let ipad_legacy = take_string(flightdeck_airspace_style_layers_json(
        FlightDeckAirspaceStyle {
            paper: false,
            ifr: false,
            high: false,
            labels: true,
            class_g: false,
            transition: false,
            restricted: true,
            military: true,
            cap_enabled: false,
        },
    ));
    let cfg = br#"{"include_labels":true}"#;
    let unified = take_string(unsafe {
        flightdeck_map_airspace_layers_json(cfg.as_ptr(), cfg.len())
    });
    assert_eq!(unified, ipad_legacy);
    assert!(unified.contains("#004c99"));
    assert!(unified.contains("#881d69"));
    assert!(unified.contains("airspace-rim-ceiling-dashed"));
}

#[test]
fn map_xr_style_ffi_builds_vertical_perspective_style_with_shared_airspace() {
    let cfg = br#"{
        "basemap": {"url": "http://127.0.0.1:4555/basemap/{z}/{x}/{y}.pbf", "is_tile_template": true, "min_zoom": 0, "max_zoom": 12},
        "airspace": {"url": "pmtiles://file:///tmp/airspace.pmtiles", "min_zoom": 2, "max_zoom": 10},
        "terrain": {"url": "http://127.0.0.1:4555/terrain/{z}/{x}/{y}.webp", "is_tile_template": true, "min_zoom": 0, "max_zoom": 12},
        "glyphs_url": "http://127.0.0.1:4555/fonts/{fontstack}/{range}.pbf"
    }"#;
    let json = take_string(unsafe { flightdeck_map_xr_style_json(cfg.as_ptr(), cfg.len()) });
    assert!(json.contains(r#""version":8"#));
    assert!(json.contains(r#""vertical-perspective""#));
    assert!(json.contains(r#""tileSize":512"#));
    assert!(json.contains(r#""encoding":"terrarium""#));
    assert!(json.contains("airspace-volumes-vfr-tier1"));
    assert!(json.contains("airspace-rim-floor-solid-tier1"));
    assert!(json.contains("airspace-rim-ceiling-dashed"));
    assert!(json.contains("airspace-label-sua"));
    assert!(!json.contains("xr-airspace-boundary"));

    let bad = br#"{not-json"#;
    assert!(
        take_string(unsafe { flightdeck_map_xr_style_json(bad.as_ptr(), bad.len()) }).is_empty()
    );
}
