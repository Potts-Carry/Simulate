//! Inputs from the iPad chart controls. Layer construction lives in FlightDeck Map.

use super::FlightDeckByteBuffer;
use super::navdata::FlightDeckSpriteImage;
use core::slice;
use flightdeck_map::airspace::style::{
    ALL_AIRSPACE_PATTERN_NAMES, AirspaceStyle, briefing_volume_layers, inspected_airspace_layers,
    render_airspace_pattern_image,
};
use flightdeck_map::navdata::AirspaceSymbologyStyle;
use flightdeck_map::style::{
    AirspaceLayersConfig, XrEarthStyleConfig, build_airspace_layers_json, build_xr_earth_style_json,
};

/// Host chart options for an airspace layer set.
#[repr(C)]
pub struct FlightDeckAirspaceStyle {
    /// The background is a raster chart.
    pub paper: bool,
    /// Use a subdued IFR overlay.
    pub ifr: bool,
    /// Limit the overlay to high altitude hazards.
    pub high: bool,
    /// Include controlled altitude callouts.
    pub labels: bool,
    /// Include Class G.
    pub class_g: bool,
    /// Include Class E transitions.
    pub transition: bool,
    /// Include prohibited, restricted and warning areas.
    pub restricted: bool,
    /// Include MOAs and alert areas.
    pub military: bool,
    /// Filter published MSL floors using the live altitude cap.
    pub cap_enabled: bool,
}

/// Builds Flightbag vector layers including volumes, boundaries and sector callouts.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_airspace_style_layers_json(
    input: FlightDeckAirspaceStyle,
) -> FlightDeckByteBuffer {
    let chart = AirspaceSymbologyStyle {
        show_controlled_altitude_labels: input.labels,
        ifr_deemphasis: input.ifr,
        high_altitude_sua_only: input.high,
    };
    let style = AirspaceStyle {
        chart,
        paper: input.paper,
        class_g: input.class_g,
        transition: input.transition,
        restricted: input.restricted,
        military: input.military,
        cap_enabled: input.cap_enabled,
        ..AirspaceStyle::default()
    };
    layers_buffer(style.layers("airspace"))
}

/// Builds the canonical MapLibre v8 airspace layer array JSON from a JSON [`AirspaceLayersConfig`].
///
/// Falls back to [`AirspaceLayersConfig::default`] when `config_json_ptr` is null or empty.
/// Returns an empty buffer if non-empty input is malformed JSON.
///
/// # Safety
///
/// When `config_json_len > 0`, `config_json_ptr` must reference `config_json_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_map_airspace_layers_json(
    config_json_ptr: *const u8,
    config_json_len: usize,
) -> FlightDeckByteBuffer {
    let config: AirspaceLayersConfig = if config_json_ptr.is_null() || config_json_len == 0 {
        AirspaceLayersConfig::default()
    } else {
        // SAFETY: Caller guarantees `config_json_ptr` references `config_json_len` readable bytes.
        let bytes = unsafe { slice::from_raw_parts(config_json_ptr, config_json_len) };
        let Ok(parsed) = serde_json::from_slice(bytes) else {
            return FlightDeckByteBuffer::empty();
        };
        parsed
    };
    FlightDeckByteBuffer::from_vec(build_airspace_layers_json(&config).into_bytes())
}

/// Builds the complete Vision Pro XR MapLibre v8 Earth style JSON from a JSON [`XrEarthStyleConfig`].
///
/// Reuses [`flightdeck_map::build_airspace_layers`] directly so XR and iPad share one source of
/// truth for airspace boundaries, volumes, dashes, and labels. Returns an empty buffer on malformed JSON.
///
/// # Safety
///
/// When `config_json_len > 0`, `config_json_ptr` must reference `config_json_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_map_xr_style_json(
    config_json_ptr: *const u8,
    config_json_len: usize,
) -> FlightDeckByteBuffer {
    let config: XrEarthStyleConfig = if config_json_ptr.is_null() || config_json_len == 0 {
        XrEarthStyleConfig::default()
    } else {
        // SAFETY: Caller guarantees `config_json_ptr` references `config_json_len` readable bytes.
        let bytes = unsafe { slice::from_raw_parts(config_json_ptr, config_json_len) };
        let Ok(parsed) = serde_json::from_slice(bytes) else {
            return FlightDeckByteBuffer::empty();
        };
        parsed
    };
    FlightDeckByteBuffer::from_vec(build_xr_earth_style_json(&config).into_bytes())
}

/// Builds the overlay for a selected airspace from the point or catalog inspector.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_inspected_airspace_layers_json() -> FlightDeckByteBuffer {
    layers_buffer(inspected_airspace_layers("inspected_airspace_highlight"))
}

/// Builds the synthetic-vision shell for selected and unselected briefing hazards.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_briefing_volume_layers_json() -> FlightDeckByteBuffer {
    layers_buffer(briefing_volume_layers("briefing_hazards"))
}

/// Lists the registered `"airspace-pattern:..."` texture names used by airspace layers.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_airspace_pattern_names_json() -> FlightDeckByteBuffer {
    let json = serde_json::json!(ALL_AIRSPACE_PATTERN_NAMES);
    FlightDeckByteBuffer::from_vec(json.to_string().into_bytes())
}

/// Rasterizes one named airspace SDF/pattern texture (`"airspace-pattern:..."`).
///
/// # Safety
///
/// When `name_len > 0`, `name_utf8` must reference `name_len` readable bytes; `out_sdf` may be
/// null or point to a writable `bool`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_render_airspace_pattern_rgba(
    name_utf8: *const u8,
    name_len: usize,
    out_sdf: *mut bool,
) -> FlightDeckSpriteImage {
    let name = if name_utf8.is_null() || name_len == 0 {
        String::new()
    } else {
        let bytes = unsafe { slice::from_raw_parts(name_utf8, name_len) };
        String::from_utf8_lossy(bytes).into_owned()
    };
    let Some(img) = render_airspace_pattern_image(name.trim()) else {
        return FlightDeckSpriteImage {
            width: 0,
            height: 0,
            pixel_ratio: 1.0,
            anchor_x: 0.0,
            anchor_y: 0.0,
            buffer: FlightDeckByteBuffer::from_vec(Vec::new()),
        };
    };
    if let Some(flag) = unsafe { out_sdf.as_mut() } {
        *flag = img.sdf;
    }
    FlightDeckSpriteImage {
        width: img.width,
        height: img.height,
        pixel_ratio: img.pixel_ratio,
        anchor_x: 0.0,
        anchor_y: 0.0,
        buffer: FlightDeckByteBuffer::from_vec(img.rgba),
    }
}

fn layers_buffer(layers: Vec<serde_json::Value>) -> FlightDeckByteBuffer {
    FlightDeckByteBuffer::from_vec(serde_json::Value::Array(layers).to_string().into_bytes())
}
