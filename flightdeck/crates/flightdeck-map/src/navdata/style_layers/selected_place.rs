//! The sign and the name of the place that the pilot has selected.

use serde_json::{Value, json};

use super::super::scale::MapSymbologyScale;
use super::super::selected_place::{NAME_SIZE, SIGN_SCALE};

/// From here on the map shows the runways of an airport, and the sign must leave them in sight.
const CLOSE_ZOOM: f64 = 12.2;

/// The room that the sign claims around itself, in points. The map writes the name of a place beside its symbol, in the
/// first free position: this room takes in all of them, so that the name of the selected place is not shown twice.
const ROOM: f64 = 10.0;

/// The layers for the points of `source_name`. They have to be the last layers of the map: the last one is placed
/// first, and the names and symbols around make room for it.
pub(super) fn selected_place_layers(source_name: &str, scale: MapSymbologyScale) -> Vec<Value> {
    let adaptive = f64::from(scale.adaptive_scale);
    let layer = |id: &str, icon: &str, name_offset: &str| {
        json!({
            "id": id,
            "type": "symbol",
            "source": source_name,
            "layout": {
                "icon-image": ["get", icon],
                "icon-size": SIGN_SCALE * adaptive,
                // The runways in the symbol of an airport turn with the map.
                "icon-rotation-alignment": ["case", ["==", ["get", "map_aligned"], true], "map", "viewport"],
                "icon-pitch-alignment": "viewport",
                "icon-allow-overlap": true,
                "icon-ignore-placement": false,
                "icon-padding": ROOM,
                "text-field": ["coalesce", ["get", "sign_name"], ""],
                "text-font": ["Noto Sans Bold"],
                "text-size": NAME_SIZE * adaptive,
                "text-variable-anchor": ["top"],
                "text-radial-offset": ["get", name_offset],
                "text-rotation-alignment": "viewport",
                "text-pitch-alignment": "viewport",
                "text-allow-overlap": true,
                "text-ignore-placement": false
            },
            "paint": { "text-color": "#ffffff", "text-halo-color": "#000000", "text-halo-width": 2.0 }
        })
    };
    let mut far = layer("selected-place", "sign", "name_offset");
    let mut close = layer("selected-place-close", "close_sign", "close_name_offset");
    if let Some(far) = far.as_object_mut() {
        far.insert("maxzoom".to_owned(), json!(CLOSE_ZOOM));
    }
    if let Some(close) = close.as_object_mut() {
        close.insert("minzoom".to_owned(), json!(CLOSE_ZOOM));
    }
    vec![far, close]
}
