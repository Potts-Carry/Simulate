//! Graphic TFR status is independent of the NASR visibility and altitude-cap settings.

use super::volumes::{Shell, base, base_datum, closed_top, top, top_datum};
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
    }
    .layers(false);
    for (role, altitude, datum, limit) in [
        ("lower", base(), base_datum(), json!(true)),
        ("upper", top(), top_datum(), closed_top()),
    ] {
        let line = json!({
            "metadata":super::volumes::rim_metadata(role == "upper"),
            "id":format!("graphic-tfr-{role}"),"type":"line","source":source,
            "filter":["all",polygon,active,limit],
            "paint":{"line-width":3.0,"line-color":ACTIVE,"line-elevation":altitude,
                "line-elevation-datum":datum}
        });
        layers.push(line);
        layers.push(json!({
            "metadata":super::volumes::rim_metadata(role == "upper"),
            "id":format!("graphic-tfr-{role}-scheduled"),"type":"line","source":source,
            "filter":["all",polygon,scheduled,limit],
            "paint":{"line-width":2.5,"line-color":SCHEDULED,"line-dasharray":[3,2],
                "line-elevation":altitude,"line-elevation-datum":datum}
        }));
    }
    layers.push(json!({
        "id":"graphic-tfr-unverified","source":source,"type":"line",
        "filter":["all",polygon,["!",["any",active,scheduled]]],
        "paint":{"line-color":UNVERIFIED,"line-width":2.4,"line-dasharray":[1,2]}
    }));
    layers.push(json!({
        "id":"graphic-tfr-label","type":"symbol","source":source,"minzoom":6.0,
        "filter":["==",["geometry-type"],"Point"],
        "layout":{"symbol-placement":"point","text-field":["get","tfr_label"],
            "text-font":["Noto Sans Bold"],"text-size":11.5,"text-line-height":1.13,
            "text-padding":6,"text-justify":"center","text-rotation-alignment":"viewport",
            "text-pitch-alignment":"viewport","text-max-width":18},
        "paint":{"text-color":color(),"text-halo-color":"#10131b","text-halo-width":1.9}
    }));
    layers
}
