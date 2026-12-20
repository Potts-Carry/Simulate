//! Single-source-of-truth MapLibre v8 style builders shared by iPad and Vision Pro XR.
//!
//! Airspace layer definitions reuse [`crate::airspace::style::AirspaceStyle`] directly so iPad
//! (`EarthStyleBuilder`) and Vision Pro (`buildXrMapLibreStyleJson`) never diverge on colors,
//! widths, dashes, tier zoom fades, `boundary_role` filters, or altitude labels.

mod basemap;
#[cfg(test)]
mod tests;

use crate::airspace::style::AirspaceStyle;
use crate::navdata::AirspaceSymbologyStyle;
use basemap::{build_dark_basemap_layers, build_terrain_layers, source_value};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Default source ID for Flightbag airspace vector tiles.
pub const DEFAULT_AIRSPACE_SOURCE_ID: &str = "airspace";
/// Default terrain exaggeration for Vision Pro XR 3D relief (matches iPad `1.0` to prevent water/coastline cracks).
pub const DEFAULT_XR_TERRAIN_EXAGGERATION: f64 = 1.0;

/// Configuration for [`build_airspace_layers_json`], unifying iPad and Vision Pro airspace styling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AirspaceLayersConfig {
    /// MapLibre vector source ID (default: `"airspace"`).
    pub source_id: String,
    /// True when volumes drape over a raster chart (`paper` opacity balance).
    pub paper: bool,
    /// Use subdued IFR deemphasis styling.
    pub ifr_deemphasis: bool,
    /// Limit overlay to high-altitude special-use airspace (`P`, `R`, `W`).
    pub high_altitude_sua_only: bool,
    /// Include controlled altitude tag sprite layers (`airspace-label-class-{b,c,d}`).
    pub include_labels: bool,
    /// Include Class G airspace.
    pub class_g: bool,
    /// Include Class E transition and enroute airspace.
    pub transition: bool,
    /// Include Prohibited, Restricted, and Warning areas.
    pub restricted: bool,
    /// Include MOAs and Alert areas.
    pub military: bool,
    /// Gate published MSL floors by the live `airspace-cap-msl-ft` global style value.
    pub cap_enabled: bool,
    /// Optional opacity multiplier (`0.1..=2.0`, default `1.0`).
    pub opacity_scale: f64,
    /// Optional override floor for layer `minzoom` (`None` preserves canonical `5.0 / 6.6 / 8.0`).
    pub min_zoom: Option<f64>,
    /// Optional override ceiling for layer `maxzoom` (`None` leaves unbounded).
    pub max_zoom: Option<f64>,
}

impl Default for AirspaceLayersConfig {
    fn default() -> Self {
        Self {
            source_id: DEFAULT_AIRSPACE_SOURCE_ID.to_owned(),
            paper: false,
            ifr_deemphasis: false,
            high_altitude_sua_only: false,
            include_labels: false,
            class_g: false,
            transition: false,
            restricted: true,
            military: true,
            cap_enabled: false,
            opacity_scale: 1.0,
            min_zoom: None,
            max_zoom: None,
        }
    }
}

/// Vector or raster-dem source descriptor accepted by [`XrEarthStyleConfig`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StyleSourceSpec {
    /// Tile template URL (`http://127.0.0.1:.../tiles/{z}/{x}/{y}`) or `pmtiles://file://...` URL.
    pub url: String,
    /// True when `url` is a tile template (`"tiles": [url]`); false for a PMTiles/TileJSON `"url"`.
    #[serde(default)]
    pub is_tile_template: bool,
    /// Minimum zoom served by the source.
    #[serde(default)]
    pub min_zoom: u8,
    /// Maximum zoom served by the source.
    pub max_zoom: u8,
    /// Optional `[west, south, east, north]` WGS-84 bounds.
    #[serde(default)]
    pub bounds: Option<[f64; 4]>,
}

/// Complete runtime configuration for [`build_xr_earth_style_json`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct XrEarthStyleConfig {
    /// Style document name (default: `"FlightDeckXR"`).
    pub name: Option<String>,
    /// Optional OpenMapTiles basemap vector source (`openmaptiles`).
    pub basemap: Option<StyleSourceSpec>,
    /// Optional Flightbag airspace vector source (`airspace`).
    pub airspace: Option<StyleSourceSpec>,
    /// Optional airport surface vector source (`airport_surface`).
    pub airport_surface: Option<StyleSourceSpec>,
    /// Optional Mapterhorn 512px Terrarium DEM source (`terrainSource` and `hillshadeSource`).
    pub terrain: Option<StyleSourceSpec>,
    /// Terrain vertical exaggeration (default: `1.2`).
    pub terrain_exaggeration: Option<f64>,
    /// Optional glyph PBF URL template (`.../fonts/{fontstack}/{range}.pbf`).
    pub glyphs_url: Option<String>,
    /// Emit opaque dark ocean/land background when a basemap is present (default: `basemap.is_some()`).
    pub include_land_background: Option<bool>,
    /// Shared airspace portrayal options delegated to [`build_airspace_layers_json`].
    pub airspace_style: AirspaceLayersConfig,
}

/// Builds the canonical MapLibre v8 airspace layer array shared by iPad and Vision Pro XR.
#[must_use]
pub fn build_airspace_layers(config: &AirspaceLayersConfig) -> Vec<Value> {
    let source_id = if config.source_id.trim().is_empty() {
        DEFAULT_AIRSPACE_SOURCE_ID
    } else {
        config.source_id.trim()
    };
    let style = AirspaceStyle {
        chart: AirspaceSymbologyStyle {
            show_controlled_altitude_labels: config.include_labels,
            ifr_deemphasis: config.ifr_deemphasis,
            high_altitude_sua_only: config.high_altitude_sua_only,
        },
        paper: config.paper,
        class_g: config.class_g,
        transition: config.transition,
        restricted: config.restricted,
        military: config.military,
        cap_enabled: config.cap_enabled,
        ..AirspaceStyle::default()
    };
    let opacity_scale = if config.opacity_scale.is_finite() {
        config.opacity_scale.clamp(0.1, 2.0)
    } else {
        1.0
    };
    let mut layers = style.layers(source_id);
    let adjust_opacity = (opacity_scale - 1.0).abs() > 1e-6;
    if adjust_opacity || config.min_zoom.is_some() || config.max_zoom.is_some() {
        for layer in &mut layers {
            apply_layer_overrides(layer, opacity_scale, config.min_zoom, config.max_zoom);
        }
    }
    layers
}

/// Serializes [`build_airspace_layers`] to compact UTF-8 JSON.
#[must_use]
pub fn build_airspace_layers_json(config: &AirspaceLayersConfig) -> String {
    Value::Array(build_airspace_layers(config)).to_string()
}

/// Builds the complete MapLibre v8 Earth style JSON used by Vision Pro Pass 1 and Pass 2.
///
/// Airspace layers are generated directly by [`build_airspace_layers`] so XR matches iPad's
/// canonical Flightbag airspace boundaries, volume shading, dashed rims, and altitude callouts.
#[must_use]
pub fn build_xr_earth_style_json(config: &XrEarthStyleConfig) -> String {
    let has_basemap = config.basemap.is_some();
    let has_glyphs = config
        .glyphs_url
        .as_deref()
        .is_some_and(|url| !url.trim().is_empty());
    let opaque_bg = config.include_land_background.unwrap_or(has_basemap);
    let mut sources = Map::new();
    let mut layers = vec![json!({
        "id": "background",
        "type": "background",
        "paint": {
            "background-color": if opaque_bg { "#131a24" } else { "rgba(0, 0, 0, 0)" },
            "background-opacity": if opaque_bg { 1.0 } else { 0.0 },
        },
    })];
    let mut root = Map::new();
    root.insert("version".to_owned(), json!(8));
    root.insert(
        "name".to_owned(),
        json!(config.name.as_deref().unwrap_or("FlightDeckXR")),
    );
    root.insert(
        "projection".to_owned(),
        json!({ "type": "vertical-perspective" }),
    );
    if let Some(glyphs) = config
        .glyphs_url
        .as_deref()
        .filter(|url| !url.trim().is_empty())
    {
        root.insert("glyphs".to_owned(), json!(glyphs));
    }
    attach_terrain_and_basemap(config, has_glyphs, &mut root, &mut sources, &mut layers);
    attach_airspace_and_surface(config, has_glyphs, &mut sources, &mut layers);
    root.insert("sources".to_owned(), Value::Object(sources));
    root.insert("layers".to_owned(), Value::Array(layers));
    Value::Object(root).to_string()
}

fn attach_terrain_and_basemap(
    config: &XrEarthStyleConfig,
    has_glyphs: bool,
    root: &mut Map<String, Value>,
    sources: &mut Map<String, Value>,
    layers: &mut Vec<Value>,
) {
    if let Some(terrain) = &config.terrain {
        let dem = source_value(terrain, "raster-dem", Some(512), Some("terrarium"));
        sources.insert("terrainSource".to_owned(), dem.clone());
        sources.insert("hillshadeSource".to_owned(), dem);
        let exag = config
            .terrain_exaggeration
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(DEFAULT_XR_TERRAIN_EXAGGERATION);
        root.insert(
            "terrain".to_owned(),
            json!({ "source": "terrainSource", "exaggeration": exag }),
        );
        layers.extend(build_terrain_layers());
    }
    if let Some(basemap) = &config.basemap {
        sources.insert(
            "openmaptiles".to_owned(),
            source_value(basemap, "vector", None, None),
        );
        layers.extend(build_dark_basemap_layers(has_glyphs));
    }
}

fn attach_airspace_and_surface(
    config: &XrEarthStyleConfig,
    has_glyphs: bool,
    sources: &mut Map<String, Value>,
    layers: &mut Vec<Value>,
) {
    if let Some(airspace) = &config.airspace {
        let air_id = if config.airspace_style.source_id.trim().is_empty() {
            DEFAULT_AIRSPACE_SOURCE_ID
        } else {
            config.airspace_style.source_id.trim()
        };
        sources.insert(
            air_id.to_owned(),
            source_value(airspace, "vector", None, None),
        );
        let mut air_layers = build_airspace_layers(&config.airspace_style);
        if !has_glyphs {
            air_layers.retain(|layer| !requires_text_glyphs(layer));
        }
        layers.extend(air_layers);
    }
    if let Some(surface) = &config.airport_surface {
        sources.insert(
            "airport_surface".to_owned(),
            source_value(surface, "vector", None, None),
        );
        layers.push(json!({
            "id": "xr-airport-surface-runway",
            "type": "fill",
            "source": "airport_surface",
            "source-layer": "runway",
            "minzoom": 10,
            "paint": { "fill-color": "#cbd5e1", "fill-opacity": 0.72 },
        }));
        layers.push(json!({
            "id": "xr-airport-surface-centerline",
            "type": "line",
            "source": "airport_surface",
            "source-layer": "centerline",
            "minzoom": 10,
            "paint": {
                "line-color": "#f8fafc",
                "line-opacity": 0.65,
                "line-width": 1.25,
                "line-dasharray": [4.0, 4.0],
            },
        }));
    }
}

fn requires_text_glyphs(layer: &Value) -> bool {
    layer.get("type").and_then(Value::as_str) == Some("symbol")
        && layer
            .get("layout")
            .and_then(|layout| layout.get("text-field"))
            .is_some()
}

fn apply_layer_overrides(
    layer: &mut Value,
    opacity_scale: f64,
    min_zoom: Option<f64>,
    max_zoom: Option<f64>,
) {
    let Some(obj) = layer.as_object_mut() else {
        return;
    };
    if let Some(min_z) = min_zoom.filter(|z| z.is_finite()) {
        let existing = obj.get("minzoom").and_then(Value::as_f64).unwrap_or(min_z);
        obj.insert("minzoom".to_owned(), json!(existing.max(min_z)));
    }
    if let Some(max_z) = max_zoom.filter(|z| z.is_finite()) {
        obj.insert("maxzoom".to_owned(), json!(max_z));
    }
    if (opacity_scale - 1.0).abs() > 1e-6
        && let Some(paint) = obj.get_mut("paint").and_then(Value::as_object_mut)
    {
        for key in ["fill-extrusion-opacity", "line-opacity"] {
            if let Some(expr) = paint.get(key).cloned() {
                paint.insert(key.to_owned(), json!(["*", expr, opacity_scale]));
            }
        }
    }
}
