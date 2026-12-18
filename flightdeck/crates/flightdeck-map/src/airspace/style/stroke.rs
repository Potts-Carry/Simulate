//! Geometry and depth policy for the airspace boundary layers.

use super::volumes::{base, base_datum, min_agl, source_datum, top, top_datum};
use serde_json::{Value, json};

pub(super) fn on_surface() -> Value {
    let datum = source_datum(false);
    json!([
        "any",
        ["==", datum, "sfc"],
        ["all", ["==", datum, "agl"], ["==", base(), 0]]
    ])
}

#[derive(Clone, Copy)]
pub(super) enum Stroke {
    Surface,
    Lower,
    TileFloor,
    Upper,
}

impl Stroke {
    pub(super) fn place(self, mut layer: Value) -> Value {
        let Some(object) = layer.as_object_mut() else {
            return layer;
        };
        let dashed = object
            .get("paint")
            .and_then(|p| p.get("line-dasharray"))
            .is_some();
        object.insert(
            "layout".into(),
            json!({
                "line-join":"round","line-cap":if dashed {"butt"} else {"round"}
            }),
        );
        let (elevation, datum) = match self {
            Self::Surface => {
                // Only unraised overlays follow the same terrain triangles as the route.
                if let Some(metadata) = object
                    .entry("metadata")
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                {
                    metadata.insert("maplibre-rs:terrain-structure".into(), json!("overlay"));
                }
                return layer;
            }
            Self::Lower => (base(), base_datum()),
            Self::TileFloor => (json!(["get", "rim_m"]), json!(["get", "rim_datum"])),
            Self::Upper => (top(), top_datum()),
        };
        if let Some(paint) = object.get_mut("paint").and_then(Value::as_object_mut) {
            paint.insert("line-elevation".into(), elevation);
            paint.insert("line-elevation-datum".into(), datum);
            paint.insert(
                "line-elevation-min-agl".into(),
                min_agl(matches!(self, Self::Upper)),
            );
        }
        layer
    }
}
