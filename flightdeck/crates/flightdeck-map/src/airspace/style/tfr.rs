//! Graphic TFR status is independent of the NASR visibility and altitude-cap settings.

use super::stroke::{Stroke, on_surface};
use super::volumes::{Shell, closed_top, rim_metadata};
use super::{AirspaceUndersideProfile, AirspaceWallProfile};
use serde_json::{Value, json};

const ACTIVE: &str = "#ff453a";
const SCHEDULED: &str = "#ffb020";
const UNVERIFIED: &str = "#bdafcf";

pub(super) fn color() -> Value {
    json!([
        "match",
        ["get", "tfr_status"],
        "ACTIVE",
        ACTIVE,
        "SCHEDULED",
        SCHEDULED,
        ["STALE", "CHECK NOTAM"],
        UNVERIFIED,
        ACTIVE
    ])
}

/// FAA graphic polygons, elevated rims and map callouts shared by the iPad and browser.
#[must_use]
pub fn graphic_tfr_layers(source: &str) -> Vec<Value> {
    let active = json!(["==", ["get", "tfr_status"], "ACTIVE"]);
    let scheduled = json!(["==", ["get", "tfr_status"], "SCHEDULED"]);
    let polygon = json!(["==", ["geometry-type"], "Polygon"]);
    let mut layers = Shell {
        id: "graphic-tfr-volume",
        source,
        tiled: false,
        filter: json!(["all", polygon, ["any", active, scheduled]]),
        color: color(),
        opacity: json!(["case", active, 0.25, 0.075]),
        interior_opacity: json!(["case", active, 0.18, 0.08]),
        underside_profile: AirspaceUndersideProfile::DEFAULT,
        wall_profile: AirspaceWallProfile::DEFAULT,
    }
    .layers(false);
    for (role, stroke, limit) in [
        ("lower", Stroke::Surface, on_surface()),
        ("floor", Stroke::Lower, json!(["!", on_surface()])),
        ("upper", Stroke::Upper, closed_top()),
    ] {
        for (suffix, status, paint) in [
            ("", &active, json!({"line-width":3.0,"line-color":ACTIVE})),
            (
                "-scheduled",
                &scheduled,
                json!({"line-width":2.5,"line-color":SCHEDULED,"line-dasharray":[3,2]}),
            ),
        ] {
            layers.push(stroke.place(json!({
                "metadata":rim_metadata(matches!(stroke, Stroke::Upper)),
                "id":format!("graphic-tfr-{role}{suffix}"),"type":"line","source":source,
                "filter":["all",polygon,status,limit],
                "paint":paint
            })));
        }
    }
    layers.push(Stroke::Surface.place(json!({
        "id":"graphic-tfr-unverified","source":source,"type":"line",
        "filter":["all",polygon,["!",["any",active,scheduled]]],
        "paint":{"line-color":UNVERIFIED,"line-width":2.4,"line-dasharray":[1,2]}
    })));
    layers.push(json!({
        "id":"graphic-tfr-label","type":"symbol","source":source,"minzoom":6.0,
        "filter":["==",["geometry-type"],"Point"],
        "layout":{"symbol-placement":"point","text-field":["get","tfr_label"],
            "symbol-height-anchor":"absolute",
            "symbol-height-offset":["case",["any",active,scheduled],super::labels::anchor_height(),["elevation"]],
            "text-font":["Noto Sans Bold"],"text-size":11.5,"text-line-height":1.13,
            "text-padding":6,"text-justify":"center","text-rotation-alignment":"viewport",
            "text-pitch-alignment":"viewport","text-max-width":18},
        "paint":{"text-color":color(),"text-halo-color":"#10131b","text-halo-width":1.9}
    }));
    layers
}
