//! The selected sector and inline EFB overlays share the same faces and limits.

use super::stroke::{Stroke, on_surface};
use super::volumes::{Shell, class, closed_top, floating, open_top, top};
use super::{AirspaceUndersideProfile, AirspaceWallProfile};
use serde_json::{Value, json};

/// Draw a selected FlightDeck sector, keeping lateral-only boundaries on the ground.
#[must_use]
pub fn inspected_airspace_layers(source: &str) -> Vec<Value> {
    let color = json!([
        "match",
        class(),
        "B",
        "#0088ff",
        "C",
        "#c026d3",
        "D",
        "#0ea5e9",
        "E",
        "#22c55e",
        "TFR",
        super::tfr::color(),
        ["P", "R"],
        "#ef4444",
        "ADIZ",
        "#d946ef",
        ["SFRA", "FRZ"],
        "#f43f5e",
        ["FIR", "ARTCC"],
        "#14b8a6",
        "UIR",
        "#818cf8",
        ["MOA", "W", "A"],
        "#f97316",
        "#38bdf8"
    ]);
    let regional_2d = json!(["has", "altitude_structure"]);
    let grounded = json!(["any", on_surface(), regional_2d]);
    let mut layers = vec![
        json!({"id":"inspected-airspace-fill","type":"fill","source":source,
            "filter":regional_2d,
            "paint":{"fill-color":color,"fill-opacity":0.16}}),
        outline(
            "inspected-airspace-outline-casing",
            source,
            &json!("#070d16"),
            json!(["case", grounded, 3.8, 2.0]),
            json!(["case", grounded, 0.38, 0.14]),
        ),
        outline(
            "inspected-airspace-outline",
            source,
            &color,
            json!(["case", grounded, 2.3, 1.25]),
            json!(["case", grounded, 0.80, 0.30]),
        ),
    ];
    layers.extend(overlay_shell(source, "inspected-airspace", &color, true));
    layers
}

/// Briefing TFRs and UAS areas share sector geometry and open-wall fading in synthetic vision.
#[must_use]
pub fn briefing_volume_layers(source: &str) -> Vec<Value> {
    let selected = json!(["==", ["get", "selected"], true]);
    let shell = Shell {
        id: "briefing-volume",
        source,
        tiled: false,
        filter: json!([
            "all",
            ["==", ["geometry-type"], "Polygon"],
            ["==", ["get", "volume"], true]
        ]),
        color: json!([
            "case",
            selected,
            "#00ffff",
            [
                "match",
                ["get", "severity"],
                "warning",
                "#ff453a",
                "caution",
                "#ffb020",
                "#8c99ad"
            ]
        ]),
        opacity: json!(["case", selected, 0.45, 0.32]),
        interior_opacity: json!(["case", selected, 0.24, 0.18]),
        underside_profile: AirspaceUndersideProfile::DEFAULT,
        wall_profile: AirspaceWallProfile::DEFAULT,
    };
    let mut layers = shell.layers(false);
    for layer in &mut layers {
        if let Some(obj) = layer.as_object_mut() {
            obj.insert("layout".into(), json!({"visibility":"none"}));
        }
    }
    layers
}

/// Simulator EFB GeoJSON may contain either altitude-tagged polygons or outlines only.
#[must_use]
pub fn airspace_geojson_layers(source: &str) -> Vec<Value> {
    let mut layers = vec![outline(
        "efb-airspace-line",
        source,
        &json!("#60a5fa"),
        json!(1.6),
        json!(0.85),
    )];
    layers.extend(overlay_shell(
        source,
        "efb-airspace",
        &super::volume_color(),
        false,
    ));
    layers
}

fn outline(id: &str, source: &str, color: &Value, width: Value, opacity: Value) -> Value {
    Stroke::Surface.place(json!({
        "id":id,"type":"line","source":source,
        "paint":{"line-color":color,"line-width":width,"line-opacity":opacity}
    }))
}

fn overlay_shell(source: &str, prefix: &str, color: &Value, selected: bool) -> Vec<Value> {
    let filter = json!([
        "all",
        ["any", open_top(), [">", top(), 0]],
        [
            "!",
            [
                "match",
                ["get", "tfr_status"],
                ["STALE", "CHECK NOTAM"],
                true,
                false
            ]
        ],
        [
            "!",
            [
                "match",
                class(),
                ["ADIZ", "FIR", "UIR", "ARTCC"],
                true,
                false
            ]
        ]
    ]);
    let opacity = if selected {
        json!(0.18)
    } else {
        super::volume_opacity(false, false)
    };
    let (underside_profile, wall_profile) = if selected {
        (AirspaceUndersideProfile::Plain, AirspaceWallProfile::Flat)
    } else {
        (
            AirspaceUndersideProfile::DEFAULT,
            AirspaceWallProfile::DEFAULT,
        )
    };
    let shell = Shell {
        id: &format!("{prefix}-volume"),
        source,
        tiled: false,
        color: color.clone(),
        filter: filter.clone(),
        interior_opacity: super::interior(&opacity),
        opacity,
        underside_profile,
        wall_profile,
    };
    let mut layers = shell.layers_with(true, !selected);
    for floor in [true, false] {
        let (role, predicate, stroke, width, opacity) = if floor {
            (
                "floor",
                json!(["coalesce", ["get", "has_floor_rim"], floating()]),
                Stroke::Lower,
                3.6,
                0.96,
            )
        } else {
            ("ceiling", closed_top(), Stroke::Upper, 4.0, 0.98)
        };
        layers.push(stroke.place(json!({
            "metadata":super::volumes::rim_metadata(selected && !floor),
            "id":format!("{prefix}-rim-{role}"),"type":"line","source":source,
            "filter":["all",filter,predicate],
            "paint":{"line-color":color,"line-width":if selected {width} else {2.15},
                "line-opacity":if selected {opacity} else {0.9}}
        })));
    }
    layers
}
