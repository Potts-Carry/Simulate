//! Geographic shell placement shared by tiled volumes and picked GeoJSON.

use super::{AirspaceUndersideProfile, AirspaceWallProfile, FacePatternSpec};
use serde_json::{Value, json};

/// Transparent end of an open wall, in metres. Never a sector limit or a rim.
const OPEN_WALL_END_M: f64 = 100_000.0;

pub(super) fn class() -> Value {
    json!(["coalesce", ["get", "class"], ["get", "class_code"], ""])
}

pub(super) fn source_datum(upper: bool) -> Value {
    let side = if upper { "upper" } else { "lower" };
    json!([
        "coalesce",
        ["get", format!("source_{side}_datum")],
        ["get", format!("{side}_datum")],
        "msl"
    ])
}

pub(super) fn unlimited(datum: Value) -> Value {
    json!([
        "any",
        [
            "match",
            datum,
            ["unl", "unlimited", "unltd", "UNL", "UNLIMITED", "UNLTD"],
            true,
            false
        ],
        ["==", ["get", "upper_unlimited"], true]
    ])
}

pub(super) fn open_top() -> Value {
    unlimited(source_datum(true))
}

pub(super) fn base() -> Value {
    json!([
        "coalesce",
        ["get", "lower_m"],
        ["*", ["get", "lower_ft"], 0.3048],
        0
    ])
}

pub(super) fn clearance_ft(upper: bool) -> &'static str {
    if upper {
        "upper_min_agl_ft"
    } else {
        "lower_min_agl_ft"
    }
}

pub(super) fn min_agl(upper: bool) -> Value {
    let key = clearance_ft(upper);
    json!(["case", ["has", key], ["*", ["get", key], 0.3048], -1])
}

pub(super) fn base_datum() -> Value {
    placement(source_datum(false))
}

fn placement(datum: Value) -> Value {
    json!(["match", datum, ["sfc", "agl"], "agl", "msl"])
}

fn transition() -> Value {
    json!([
        "all",
        ["==", class(), "E"],
        ["==", ["get", "display_upper_datum"], "agl"],
        ["has", "display_upper_m"]
    ])
}

/// A Class E transition has an intentional chart step. Outside such a step
/// neither "and above" nor an absent limit justifies a roof at a nominal height.
fn floor_only() -> Value {
    let descriptor = json!([
        "coalesce",
        ["get", "sector_upper_descriptor"],
        source_datum(true)
    ]);
    json!([
        "any",
        ["==", descriptor, "unspecified"],
        [
            "all",
            ["match", descriptor, ["AA", "aa"], true, false],
            ["!", transition()]
        ]
    ])
}

pub(super) fn closed_top() -> Value {
    json!([
        "all",
        ["!", open_top()],
        ["!", floor_only()],
        ["any", ["has", "upper_m"], ["has", "upper_ft"], transition()]
    ])
}

pub(super) fn top() -> Value {
    // An AGL transition step is an intentional chart surface. Only the top of
    // this slab can place its walls. A sector may span many more slabs.
    json!([
        "case",
        transition(),
        ["get", "display_upper_m"],
        [
            "coalesce",
            ["get", "upper_m"],
            ["*", ["get", "upper_ft"], 0.3048]
        ]
    ])
}

pub(super) fn top_datum() -> Value {
    json!(["case", transition(), "agl", placement(source_datum(true))])
}

pub(super) fn floating() -> Value {
    json!(["all", ["!=", source_datum(false), "sfc"], [">", base(), 0]])
}

pub(super) fn part() -> Value {
    json!(["coalesce", ["get", "part"], "full"])
}

// Perspective separates top and bottom rims even in plan view. Only the
// elevated rim waits for tilt. External SVS views always show both.
pub(super) fn rim_metadata(elevated: bool) -> Value {
    if elevated {
        json!({"maplibre-rs:min-pitch": 8.0})
    } else {
        json!({})
    }
}

pub(super) struct Shell<'a> {
    pub(super) id: &'a str,
    pub(super) source: &'a str,
    pub(super) tiled: bool,
    pub(super) filter: Value,
    pub(super) color: Value,
    pub(super) opacity: Value,
    pub(super) interior_opacity: Value,
    pub(super) underside_profile: AirspaceUndersideProfile,
    pub(super) wall_profile: AirspaceWallProfile,
}

fn insert_face_pattern(
    obj: &mut serde_json::Map<String, Value>,
    face: &str,
    spec: FacePatternSpec,
) {
    obj.insert(format!("fill-extrusion-{face}-pattern"), json!(spec.image));
    obj.insert(
        format!("fill-extrusion-{face}-pattern-cells"),
        json!(spec.cells),
    );
    obj.insert(
        format!("fill-extrusion-{face}-pattern-lod"),
        json!(spec.lod),
    );
    obj.insert(
        format!("fill-extrusion-{face}-pattern-style"),
        json!(spec.style),
    );
}

impl Shell<'_> {
    fn layer(
        &self,
        suffix: &str,
        predicate: Value,
        part: Value,
        profile: Option<&str>,
        floor_pattern: Option<FacePatternSpec>,
        wall_pattern: Option<FacePatternSpec>,
    ) -> Value {
        let fade = matches!(profile, Some("fade-top" | "open-density"));
        let opacity = if profile == Some("density") {
            &self.interior_opacity
        } else {
            &self.opacity
        };
        let height = if fade { json!(OPEN_WALL_END_M) } else { top() };
        let datum = if fade { json!("msl") } else { top_datum() };
        let mut paint = json!({
            "fill-extrusion-translucent":true, "fill-extrusion-vertical-gradient":true,
            "fill-extrusion-part":part, "fill-extrusion-base":base(), "fill-extrusion-height":height,
            "fill-extrusion-base-datum":base_datum(),"fill-extrusion-height-datum":datum,
            "fill-extrusion-base-min-agl":min_agl(false),"fill-extrusion-height-min-agl":min_agl(true),
            "fill-extrusion-color":self.color,"fill-extrusion-opacity":opacity,
        });
        if let Some(obj) = paint.as_object_mut() {
            if let Some(mode) = profile {
                obj.insert("fill-extrusion-translucent-profile".into(), json!(mode));
            }
            if let Some(spec) = floor_pattern {
                insert_face_pattern(obj, "floor", spec);
            }
            if let Some(spec) = wall_pattern {
                insert_face_pattern(obj, "wall", spec);
            }
        }
        let mut layer = json!({
            "id":format!("{}{suffix}",self.id),"source":self.source,"type":"fill-extrusion",
            "filter":["all",self.filter,predicate],"paint":paint,
        });
        if self.tiled
            && let Some(obj) = layer.as_object_mut()
        {
            obj.insert("source-layer".into(), json!("airspace"));
        }
        layer
    }

    pub(super) fn layers(&self, include_shelves: bool) -> Vec<Value> {
        self.layers_with(include_shelves, true)
    }

    pub(super) fn layers_with(&self, include_shelves: bool, include_interior: bool) -> Vec<Value> {
        let finite = closed_top();
        let shelves = json!(["match", class(), ["B", "C"], true, false]);
        let floor = json!([
            "all",
            floor_only(),
            ["match", part(), ["floor", "full"], true, false]
        ]);
        let wall_pattern = self.wall_profile.pattern_spec();
        let primary_predicate = if include_shelves {
            json!([
                "all",
                ["any", finite.clone(), floor],
                ["!", shelves.clone()]
            ])
        } else {
            json!(["any", finite.clone(), floor])
        };
        let mut layers = vec![self.layer(
            "",
            primary_predicate,
            json!(["case", floor_only(), "floor", part()]),
            None,
            None,
            wall_pattern,
        )];
        if include_shelves {
            layers.push(self.layer(
                "-shelves",
                json!(["all", finite.clone(), shelves]),
                part(),
                None,
                self.underside_profile.pattern_spec(),
                wall_pattern,
            ));
        }
        // Each wall slab owns the interior. Exposed terrace faces can span
        // multiple slabs and must never contribute a second density integral.
        let slab = json!(["match", part(), ["walls", "full"], true, false]);
        let open_walls = json!(["all", open_top(), slab]);
        layers.push(self.layer(
            "-open",
            open_walls.clone(),
            json!("walls"),
            Some("fade-top"),
            None,
            None,
        ));
        let floor = json!([
            "all",
            open_top(),
            floating(),
            ["match", part(), ["floor", "full"], true, false]
        ]);
        layers.push(self.layer("-open-floor", floor, json!("floor"), None, None, None));
        if include_interior {
            // The triangulation masks a depth integral. UNL has no physical roof or ceiling rim.
            layers.push(self.layer(
                "-interior",
                json!(["all", finite, slab]),
                json!("roof"),
                Some("density"),
                None,
                None,
            ));
            layers.push(self.layer(
                "-open-interior",
                open_walls,
                json!("roof"),
                Some("open-density"),
                None,
                None,
            ));
        }
        layers
    }
}
