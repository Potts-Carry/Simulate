use super::*;
use crate::airspace::style::AirspaceStyle;
use crate::navdata::AirspaceSymbologyStyle;

#[test]
fn airspace_layers_match_canonical_ipad_airspace_style_exactly() {
    let cfg = AirspaceLayersConfig {
        include_labels: true,
        ..AirspaceLayersConfig::default()
    };
    let expected = AirspaceStyle {
        chart: AirspaceSymbologyStyle {
            show_controlled_altitude_labels: true,
            ifr_deemphasis: false,
            high_altitude_sua_only: false,
        },
        ..AirspaceStyle::default()
    }
    .layers("airspace");
    assert_eq!(build_airspace_layers(&cfg), expected);

    let encoded = serde_json::to_string(&expected).unwrap_or_default();
    assert!(encoded.contains("#004c99"));
    assert!(encoded.contains("#881d69"));
    assert!(encoded.contains("#a80f2b"));
    assert!(encoded.contains("#223b8a"));
    assert!(encoded.contains("airspace-rim-ceiling-dashed"));
    assert!(encoded.contains("[4,3]"));
    assert!(encoded.contains("airspace-label-class-b"));
    assert!(encoded.contains("airspace-label-sua"));
}

#[test]
fn xr_earth_style_uses_canonical_airspace_and_512px_terrarium_dem() {
    let cfg = XrEarthStyleConfig {
        basemap: Some(StyleSourceSpec {
            url: "http://127.0.0.1:4555/basemap/{z}/{x}/{y}.pbf".to_owned(),
            is_tile_template: true,
            min_zoom: 0,
            max_zoom: 12,
            bounds: Some([-180.0, -85.051_129, 180.0, 85.051_129]),
        }),
        airspace: Some(StyleSourceSpec {
            url: "pmtiles://file:///tmp/airspace.pmtiles".to_owned(),
            is_tile_template: false,
            min_zoom: 2,
            max_zoom: 10,
            bounds: Some([-125.0, 24.0, -66.0, 50.0]),
        }),
        airport_surface: Some(StyleSourceSpec {
            url: "pmtiles://file:///tmp/surface.pmtiles".to_owned(),
            is_tile_template: false,
            min_zoom: 10,
            max_zoom: 15,
            bounds: None,
        }),
        terrain: Some(StyleSourceSpec {
            url: "http://127.0.0.1:4555/terrain/{z}/{x}/{y}.webp".to_owned(),
            is_tile_template: true,
            min_zoom: 0,
            max_zoom: 12,
            bounds: None,
        }),
        glyphs_url: Some("http://127.0.0.1:4555/fonts/{fontstack}/{range}.pbf".to_owned()),
        ..XrEarthStyleConfig::default()
    };
    let raw = build_xr_earth_style_json(&cfg);
    let doc: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    assert_eq!(doc.get("version").and_then(Value::as_i64), Some(8));
    assert_eq!(
        doc.pointer("/projection/type").and_then(Value::as_str),
        Some("vertical-perspective")
    );
    assert_eq!(
        doc.pointer("/sources/terrainSource/tileSize")
            .and_then(Value::as_u64),
        Some(512)
    );
    assert_eq!(
        doc.pointer("/sources/terrainSource/encoding")
            .and_then(Value::as_str),
        Some("terrarium")
    );
    assert_eq!(
        doc.pointer("/terrain/source").and_then(Value::as_str),
        Some("terrainSource")
    );
    assert!(raw.contains("airspace-volumes-vfr-tier1"));
    assert!(raw.contains("airspace-rim-ceiling-dashed"));
    assert!(raw.contains("airspace-label-sua"));
    assert!(raw.contains("aero-dark-city-labels"));
    assert!(raw.contains("xr-airport-surface-runway"));
    assert!(!raw.contains("xr-airspace-boundary"));
    assert_eq!(
        doc.pointer("/terrain/exaggeration").and_then(Value::as_f64),
        Some(1.0)
    );
}

#[test]
fn water_layer_is_flat_solid_above_terrain_without_seams_or_patterns() {
    let cfg = XrEarthStyleConfig {
        basemap: Some(StyleSourceSpec {
            url: "http://127.0.0.1:4555/basemap/{z}/{x}/{y}.pbf".to_owned(),
            is_tile_template: true,
            min_zoom: 0,
            max_zoom: 12,
            bounds: None,
        }),
        terrain: Some(StyleSourceSpec {
            url: "http://127.0.0.1:4555/terrain/{z}/{x}/{y}.webp".to_owned(),
            is_tile_template: true,
            min_zoom: 0,
            max_zoom: 12,
            bounds: None,
        }),
        ..XrEarthStyleConfig::default()
    };
    let doc: Value = serde_json::from_str(&build_xr_earth_style_json(&cfg)).unwrap_or(Value::Null);
    let layers = doc
        .get("layers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let idx = |id: &str| {
        layers
            .iter()
            .position(|l| l.get("id").and_then(Value::as_str) == Some(id))
    };
    let (Some(relief_i), Some(hill_i), Some(water_i)) = (
        idx("xr-terrain-color-relief"),
        idx("xr-terrain-hillshade"),
        idx("aero-dark-water"),
    ) else {
        panic!("missing expected terrain/water layers");
    };
    assert!(water_i > relief_i && water_i > hill_i);
    if let Some(water) = layers.get(water_i) {
        assert_eq!(
            water
                .pointer("/paint/fill-antialias")
                .and_then(Value::as_bool),
            Some(false)
        );
        assert_eq!(
            water.pointer("/paint/fill-color").and_then(Value::as_str),
            Some("#080e18")
        );
        assert_eq!(
            water
                .pointer("/paint/fill-outline-color")
                .and_then(Value::as_str),
            Some("#080e18")
        );
        assert_eq!(
            water.pointer("/paint/fill-opacity").and_then(Value::as_f64),
            Some(1.0)
        );
        assert!(water.pointer("/paint/fill-pattern").is_none());
    }
}

#[test]
fn xr_style_without_glyphs_omits_text_symbol_layers_and_respects_overrides() {
    let cfg = XrEarthStyleConfig {
        basemap: Some(StyleSourceSpec {
            url: "pmtiles://file:///tmp/world_basemap.pmtiles".to_owned(),
            is_tile_template: false,
            min_zoom: 0,
            max_zoom: 5,
            bounds: None,
        }),
        airspace: Some(StyleSourceSpec {
            url: "pmtiles://file:///tmp/airspace.pmtiles".to_owned(),
            is_tile_template: false,
            min_zoom: 2,
            max_zoom: 10,
            bounds: None,
        }),
        glyphs_url: None,
        airspace_style: AirspaceLayersConfig {
            opacity_scale: 0.75,
            min_zoom: Some(6.0),
            max_zoom: Some(14.0),
            ..AirspaceLayersConfig::default()
        },
        ..XrEarthStyleConfig::default()
    };
    let doc: Value = serde_json::from_str(&build_xr_earth_style_json(&cfg)).unwrap_or(Value::Null);
    let layers = doc
        .get("layers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert!(!layers.iter().any(requires_text_glyphs));
    let air_tier1 = layers.iter().find(|layer| {
        layer.get("id").and_then(Value::as_str) == Some("airspace-rim-floor-solid-tier1")
    });
    assert!(air_tier1.is_some());
    if let Some(layer) = air_tier1 {
        assert_eq!(layer.get("minzoom").and_then(Value::as_f64), Some(6.0));
        assert_eq!(layer.get("maxzoom").and_then(Value::as_f64), Some(14.0));
        let op = layer
            .pointer("/paint/line-opacity/0")
            .and_then(Value::as_str);
        assert_eq!(op, Some("*"));
    }
}
