//! Shared dark aeronautical `openmaptiles` basemap and 512px Terrarium DEM terrain layers.

use super::StyleSourceSpec;
use serde_json::{Map, Value, json};

pub(super) fn source_value(
    spec: &StyleSourceSpec,
    source_type: &str,
    tile_size: Option<u32>,
    encoding: Option<&str>,
) -> Value {
    let mut map = Map::new();
    map.insert("type".to_owned(), json!(source_type));
    if spec.is_tile_template {
        map.insert("tiles".to_owned(), json!([spec.url]));
    } else {
        map.insert("url".to_owned(), json!(spec.url));
    }
    map.insert("minzoom".to_owned(), json!(spec.min_zoom));
    map.insert("maxzoom".to_owned(), json!(spec.max_zoom));
    if let Some(size) = tile_size {
        map.insert("tileSize".to_owned(), json!(size));
    }
    if let Some(enc) = encoding {
        map.insert("encoding".to_owned(), json!(enc));
    }
    if let Some(bounds) = spec.bounds {
        map.insert("bounds".to_owned(), json!(bounds));
    }
    Value::Object(map)
}

pub(super) fn build_terrain_layers() -> Vec<Value> {
    vec![
        json!({
            "id": "xr-terrain-color-relief",
            "type": "color-relief",
            "source": "terrainSource",
            "paint": {
                "color-relief-color": [
                    "interpolate", ["linear"], ["elevation"],
                    -50, "#0a2238",
                    0, "#1d3848",
                    150, "#24473e",
                    600, "#3b5241",
                    1400, "#5c5342",
                    2400, "#756858",
                    3600, "#a8b2be",
                ],
                "color-relief-opacity": 0.78,
            },
        }),
        json!({
            "id": "xr-terrain-hillshade",
            "type": "hillshade",
            "source": "hillshadeSource",
            "paint": {
                "hillshade-exaggeration": 0.58,
                "hillshade-illumination-direction": 315,
                "hillshade-highlight-color": "#fff8e8",
                "hillshade-shadow-color": "#09111b",
                "hillshade-accent-color": "#1c344a",
            },
        }),
    ]
}

pub(super) fn build_dark_basemap_layers(has_glyphs: bool) -> Vec<Value> {
    let mut layers = build_dark_basemap_fills();
    layers.extend(build_dark_basemap_lines());
    if has_glyphs {
        layers.extend(build_dark_basemap_labels());
    }
    layers
}

fn build_dark_basemap_fills() -> Vec<Value> {
    vec![
        json!({
            "id": "aero-dark-landcover",
            "type": "fill",
            "source": "openmaptiles",
            "source-layer": "landcover",
            "paint": {
                "fill-color": [
                    "match", ["get", "class"],
                    "wood", "#15202b",
                    "forest", "#15202b",
                    "grass", "#151f29",
                    "ice", "#1d2836",
                    "sand", "#1b212a",
                    "#141c26",
                ],
                "fill-opacity": 0.55,
            },
        }),
        json!({
            "id": "aero-dark-park",
            "type": "fill",
            "source": "openmaptiles",
            "source-layer": "park",
            "minzoom": 5,
            "paint": { "fill-color": "#16242d", "fill-opacity": 0.40 },
        }),
        json!({
            "id": "aero-dark-urban",
            "type": "fill",
            "source": "openmaptiles",
            "source-layer": "landuse",
            "minzoom": 5,
            "filter": ["match", ["get", "class"], ["residential", "commercial", "industrial", "suburb"], true, false],
            "paint": { "fill-color": "#1c2533", "fill-opacity": 0.58 },
        }),
        json!({
            "id": "aero-dark-water",
            "type": "fill",
            "source": "openmaptiles",
            "source-layer": "water",
            "paint": {
                "fill-color": "#080e18",
                "fill-outline-color": "#080e18",
                "fill-antialias": false,
                "fill-opacity": 1.0,
            },
        }),
        json!({
            "id": "aero-dark-buildings",
            "type": "fill",
            "source": "openmaptiles",
            "source-layer": "building",
            "minzoom": 13.0,
            "paint": {
                "fill-color": "#1e2b3d",
                "fill-outline-color": "#384b66",
                "fill-opacity": 0.85,
            },
        }),
    ]
}

fn build_dark_basemap_lines() -> Vec<Value> {
    vec![
        json!({
            "id": "aero-dark-waterway",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "waterway",
            "minzoom": 6,
            "layout": { "line-join": "round", "line-cap": "round" },
            "paint": {
                "line-color": "#112136",
                "line-width": ["interpolate", ["linear"], ["zoom"], 6, 0.6, 12, 1.8],
                "line-opacity": 0.85,
            },
        }),
        json!({
            "id": "aero-dark-highways",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "transportation",
            "minzoom": 8,
            "filter": ["match", ["get", "class"], ["motorway", "trunk", "primary"], true, false],
            "layout": { "line-join": "round", "line-cap": "round" },
            "paint": {
                "line-color": ["match", ["get", "class"], "motorway", "#28374a", "#1f2b3b"],
                "line-width": ["interpolate", ["linear"], ["zoom"], 8, 0.55, 13, 1.6],
                "line-opacity": 0.45,
            },
        }),
        json!({
            "id": "aero-dark-state-boundaries",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "boundary",
            "minzoom": 3.5,
            "filter": ["all", ["==", ["get", "admin_level"], 4], ["!=", ["get", "maritime"], 1]],
            "layout": { "line-join": "round", "line-cap": "butt" },
            "paint": {
                "line-color": "#384c66",
                "line-dasharray": [4, 3],
                "line-width": 0.85,
                "line-opacity": 0.70,
            },
        }),
        json!({
            "id": "aero-dark-country-boundaries",
            "type": "line",
            "source": "openmaptiles",
            "source-layer": "boundary",
            "filter": ["all", ["==", ["get", "admin_level"], 2], ["!=", ["get", "maritime"], 1]],
            "layout": { "line-join": "round", "line-cap": "round" },
            "paint": {
                "line-color": "#526a87",
                "line-width": ["interpolate", ["linear"], ["zoom"], 1, 0.7, 7, 1.3],
                "line-opacity": 0.82,
            },
        }),
    ]
}

fn build_dark_basemap_labels() -> Vec<Value> {
    let name_en = json!([
        "coalesce",
        ["get", "name:en"],
        ["get", "name:latin"],
        ["get", "name"]
    ]);
    let mut labels = vec![
        json!({
            "id": "aero-dark-water-labels",
            "type": "symbol",
            "source": "openmaptiles",
            "source-layer": "water_name",
            "minzoom": 6.5,
            "layout": {
                "text-field": name_en,
                "text-font": ["Noto Sans Italic"],
                "text-size": ["interpolate", ["linear"], ["zoom"], 6.5, 10, 11, 13],
                "text-pitch-alignment": "viewport",
            },
            "paint": {
                "text-color": "#456e99",
                "text-halo-color": "#060c16",
                "text-halo-width": 1.4,
            },
        }),
        json!({
            "id": "aero-dark-peak-labels",
            "type": "symbol",
            "source": "openmaptiles",
            "source-layer": "mountain_peak",
            "minzoom": 8.5,
            "layout": {
                "text-field": ["concat", name_en, " ", ["to-string", ["round", ["coalesce", ["get", "ele_ft"], 0]]], "'"],
                "text-font": ["Noto Sans Italic"],
                "text-size": 9.5,
                "text-padding": 10,
                "text-pitch-alignment": "viewport",
            },
            "paint": {
                "text-color": "#7b8fa8",
                "text-halo-color": "#0a1019",
                "text-halo-width": 1.3,
            },
        }),
    ];
    labels.extend(build_dark_place_labels(&name_en));
    labels
}

fn build_dark_place_labels(name_en: &Value) -> Vec<Value> {
    vec![
        json!({
            "id": "aero-dark-state-labels",
            "type": "symbol",
            "source": "openmaptiles",
            "source-layer": "place",
            "minzoom": 3.8,
            "maxzoom": 8.5,
            "filter": ["==", ["get", "class"], "state"],
            "layout": {
                "text-field": name_en,
                "text-font": ["Noto Sans Bold"],
                "text-transform": "uppercase",
                "text-padding": 12,
                "symbol-sort-key": ["coalesce", ["get", "rank"], 4],
                "text-size": ["interpolate", ["linear"], ["zoom"], 4.0, 9.5, 7.5, 12.0],
                "text-pitch-alignment": "viewport",
            },
            "paint": {
                "text-color": "#566e8c",
                "text-halo-color": "#09101a",
                "text-halo-width": 1.4,
                "text-opacity": ["interpolate", ["linear"], ["zoom"], 3.8, 0.0, 4.4, 1.0, 7.5, 1.0, 8.3, 0.0],
            },
        }),
        json!({
            "id": "aero-dark-city-labels",
            "type": "symbol",
            "source": "openmaptiles",
            "source-layer": "place",
            "minzoom": 5.2,
            "filter": [
                "all",
                ["match", ["get", "class"], ["city", "town"], true, false],
                ["<=", ["coalesce", ["get", "rank"], 8], 7],
            ],
            "layout": {
                "text-field": name_en,
                "text-font": ["Noto Sans Regular"],
                "symbol-sort-key": ["coalesce", ["get", "rank"], 8],
                "text-size": ["interpolate", ["linear"], ["zoom"], 5.5, 10, 11, 12.5],
                "text-padding": 8,
                "text-pitch-alignment": "viewport",
            },
            "paint": {
                "text-color": "#7388a3",
                "text-halo-color": "#0a1019",
                "text-halo-width": 1.4,
                "text-opacity": ["interpolate", ["linear"], ["zoom"], 5.2, 0.0, 5.8, 1.0],
            },
        }),
    ]
}
