//! Shared MapLibre airspace portrayal for the iPad map, SVS, and simulator EFB.

mod labels;
mod overlay;
mod patterns;
mod profiles;
mod stroke;
#[cfg(test)]
mod tests;
mod tfr;
mod volumes;

pub use overlay::{airspace_geojson_layers, briefing_volume_layers, inspected_airspace_layers};
pub use patterns::{
    ALL_AIRSPACE_PATTERN_NAMES, AirspacePatternImage, default_airspace_pattern_images,
    render_airspace_pattern_image, required_airspace_pattern_images,
};
pub use profiles::{AirspaceUndersideProfile, AirspaceWallProfile, FacePatternSpec};
pub use tfr::graphic_tfr_layers;

use crate::navdata::{AirspaceSymbologyStyle, MapStylePresetId};
use serde_json::{Value, json};
use stroke::{Stroke, on_surface};
use volumes::{Shell, class, closed_top, source_datum};

/// FlightDeck visibility controls and chart-dependent styling.
#[derive(Clone, Copy, Debug)]
pub struct AirspaceStyle {
    /// Active VFR or IFR symbology after resolving chart overrides.
    pub chart: AirspaceSymbologyStyle,
    /// True when the volumes are over a raster chart.
    pub paper: bool,
    /// Enables Class G.
    pub class_g: bool,
    /// Enables transition and enroute Class E.
    pub transition: bool,
    /// Enables prohibited, restricted, and warning areas.
    pub restricted: bool,
    /// Enables MOAs and alert areas.
    pub military: bool,
    /// Follow the live `airspace-cap-msl-ft` global style value when available.
    pub cap_enabled: bool,
    /// Compile-time selectable pattern on exposed Class B and Class C undersides.
    pub underside_profile: AirspaceUndersideProfile,
    /// Compile-time selectable shading on closed-top airspace side walls.
    pub wall_profile: AirspaceWallProfile,
}

impl Default for AirspaceStyle {
    fn default() -> Self {
        Self {
            chart: AirspaceSymbologyStyle::for_preset(MapStylePresetId::Vfr),
            paper: false,
            class_g: false,
            transition: false,
            restricted: true,
            military: true,
            cap_enabled: false,
            underside_profile: AirspaceUndersideProfile::DEFAULT,
            wall_profile: AirspaceWallProfile::DEFAULT,
        }
    }
}

impl AirspaceStyle {
    /// Builds chart layers for a Flightbag vector source, ordered from surface to labels.
    #[must_use]
    pub fn layers(&self, source: &str) -> Vec<Value> {
        let filter = self.filter();
        let mut layers = Vec::new();
        for tier in tiers() {
            let selected = json!(["all", filter, tier.filter]);
            let opacity = volume_opacity(self.chart.ifr_deemphasis, self.paper);
            let shell = Shell {
                id: &format!("airspace-volumes-vfr-{}", tier.name),
                source,
                tiled: true,
                filter: selected.clone(),
                color: volume_color(),
                interior_opacity: tier.fade(interior(&opacity)),
                opacity: tier.fade(opacity),
                underside_profile: self.underside_profile,
                wall_profile: self.wall_profile,
            };
            layers.push(self.rim(source, &tier, &selected, "surface_floor"));
            if tier.name != "tier3" {
                layers.push(self.rim(source, &tier, &selected, "sua_surface"));
            }
            layers.push(self.rim(source, &tier, &selected, "floor"));
            for mut layer in shell.layers(matches!(tier.name, "tier1" | "tier2")) {
                if let Some(obj) = layer.as_object_mut() {
                    obj.insert("minzoom".into(), json!(tier.zoom));
                }
                layers.push(layer);
            }
            layers.push(self.rim(source, &tier, &selected, "ceiling"));
        }
        if !self.chart.high_altitude_sua_only {
            layers.push(self.dashed_rim(source, &filter, true));
            layers.push(self.dashed_rim(source, &filter, false));
        }
        layers.extend(labels::layers(source, &filter, self));
        layers
    }

    fn filter(&self) -> Value {
        let mut clauses = vec![
            json!("all"),
            json!(["!=", ["get", "is_enroute_blanket"], true]),
        ];
        if self.cap_enabled {
            let floor_ft = json!([
                "coalesce",
                ["get", "lower_ft"],
                ["/", volumes::base(), 0.3048]
            ]);
            // AGL and flight levels cannot be compared to MSL without terrain or pressure.
            // Manifold wall bases can be intermediate cuts through a single visible sector.
            clauses.push(json!([
                "any",
                ["match", class(), ["P", "R", "W", "TFR"], true, false],
                ["!=", source_datum(false), "msl"],
                ["match", volumes::part(), ["walls", "roof"], true, false],
                [
                    "<=",
                    floor_ft,
                    [
                        "coalesce",
                        ["global-state", "airspace-cap-msl-ft"],
                        floor_ft
                    ]
                ]
            ]));
        }
        if !self.class_g {
            clauses.push(json!(["!=", class(), "G"]));
            clauses.push(json!(["!=", ["get", "local_type"], "CLASS_G"]));
        }
        if !self.restricted {
            clauses.push(json!([
                "!",
                ["match", class(), ["P", "R", "W"], true, false]
            ]));
        }
        if !self.military {
            clauses.push(json!(["!", ["match", class(), ["MOA", "A"], true, false]]));
        }
        if self.chart.high_altitude_sua_only {
            clauses.push(json!(["match", class(), ["P", "R", "W"], true, false]));
        } else if self.chart.ifr_deemphasis {
            clauses.push(json!([
                "match",
                class(),
                ["B", "C", "NSA", "P", "R", "W", "MOA", "A", "G"],
                true,
                false
            ]));
        } else if !self.transition {
            clauses.push(json!([
                "!",
                [
                    "match",
                    ["get", "local_type"],
                    ["CLASS_E5", "CLASS_E6", "CLASS_E_OTHER"],
                    true,
                    false
                ]
            ]));
        }
        Value::Array(clauses)
    }

    fn rim(&self, source: &str, tier: &Tier, filter: &Value, role: &str) -> Value {
        let ifr = self.chart.ifr_deemphasis;
        let (bc_width, bc_alpha, other) = if ifr {
            (1.05, 0.24, 0.48)
        } else {
            (2.15, 0.9, 0.88)
        };
        let mut selected = json!(["all", filter, ["==", ["get", "boundary_role"], role]]);
        let mut source_layer = "airspace_boundary";
        let (name, stroke) = match role {
            // A surface warning or alert may have no lower chain in the boundary
            // layer. An open column can also have no ceiling chain to follow.
            "sua_surface" => {
                selected = json!([
                    "all",
                    filter,
                    ["==", volumes::part(), "full"],
                    on_surface(),
                    ["match", class(), ["W", "MOA", "A"], true, false]
                ]);
                source_layer = "airspace";
                ("sua-surface", Stroke::Surface)
            }
            "surface_floor" => ("surface", Stroke::Surface),
            "ceiling" => {
                selected = json!([
                    "all",
                    selected,
                    closed_top(),
                    [
                        "match",
                        class(),
                        ["B", "C", "P", "R", "W", "A", "MOA"],
                        true,
                        false
                    ]
                ]);
                ("ceiling", Stroke::Upper)
            }
            _ => ("floor", Stroke::TileFloor),
        };
        let opacity = tier.fade(json!([
            "match",
            class(),
            ["B", "C"],
            bc_alpha,
            "P",
            0.98,
            ["R", "W", "NSA"],
            0.94,
            other
        ]));
        stroke.place(json!({
            "id":format!("airspace-rim-{name}-solid-{}",tier.name),"type":"line",
            "source":source,"source-layer":source_layer,"minzoom":tier.zoom,"filter":selected,
            "paint":{
                "line-color":["match",class(),"B","#004c99","C","#881d69","P","#a80f2b",
                    ["R","W"],"#223b8a",["A","MOA","NSA"],"#881d69","#004c99"],
                "line-width":["match",class(),["B","C"],bc_width,"P",2.6,["R","W"],2.0,1.45],
                "line-opacity":opacity,
            }
        }))
    }

    fn dashed_rim(&self, source: &str, filter: &Value, surface: bool) -> Value {
        let ifr = self.chart.ifr_deemphasis;
        let (id, classes, color, width, opacity) = if ifr {
            (
                "airspace-rim-nsa-ifr",
                json!(["==", class(), "NSA"]),
                json!("#9e1c68"),
                2.1,
                0.94,
            )
        } else {
            (
                "airspace-rim-ceiling-dashed",
                json!([
                    "any",
                    ["match", class(), ["D", "NSA"], true, false],
                    [
                        "match",
                        ["get", "local_type"],
                        ["CLASS_E2", "CLASS_E3", "CLASS_E4"],
                        true,
                        false
                    ]
                ]),
                json!(["match", class(), "D", "#004c99", "#881d69"]),
                1.9,
                0.9,
            )
        };
        // The archive carries the exterior dashed perimeter on the ceiling
        // chain. Reuse its outside edges for sectors that start at the surface.
        let (id, stroke, limits) = if surface {
            (format!("{id}-surface"), Stroke::Surface, on_surface())
        } else {
            (id.to_owned(), Stroke::Upper, closed_top())
        };
        stroke.place(json!({
            "id":id,"source":source,"source-layer":"airspace_boundary","type":"line","minzoom":8.0,
            "filter":["all",filter,limits,["==",["get","boundary_role"],"ceiling"],classes],
            "paint":{
                "line-color":color,"line-dasharray":[4,3],"line-width":width,
                "line-opacity":["interpolate",["linear"],["zoom"],8.0,0.0,8.9,opacity]}
        }))
    }
}

fn interior(opacity: &Value) -> Value {
    // Stacked Class B slabs must leave the chart legible through the entire shelf.
    json!(["*", opacity, ["match", class(), "B", 0.28, "E", 0.3, 0.65]])
}

fn volume_opacity(ifr: bool, paper: bool) -> Value {
    let bc = if ifr {
        0.04
    } else if paper {
        0.13
    } else {
        0.23
    };
    let d = if paper { 0.10 } else { 0.19 };
    let e = if paper { 0.10 } else { 0.17 };
    let moa = if ifr {
        0.025
    } else if paper {
        0.03
    } else {
        0.10
    };
    json!([
        "match",
        class(),
        ["B", "C"],
        bc,
        "D",
        d,
        "E",
        ["match", ["get", "local_type"], "CLASS_E5", 0.06, e],
        "G",
        0.05,
        "P",
        0.32,
        "R",
        0.22,
        "W",
        0.16,
        ["A", "MOA"],
        moa,
        "NSA",
        0.22,
        0.14
    ])
}

fn volume_color() -> Value {
    json!([
        "match",
        class(),
        "B",
        "#0072ce",
        "C",
        "#9e2a7b",
        "D",
        "#0060b8",
        "E",
        "#9e2a7b",
        "G",
        "#475569",
        "P",
        "#c81d3c",
        "R",
        "#29489e",
        "W",
        "#3457b2",
        ["A", "MOA"],
        "#8f3270",
        "NSA",
        "#b02376",
        "#0072ce"
    ])
}

struct Tier {
    name: &'static str,
    zoom: f64,
    filter: Value,
}

impl Tier {
    fn fade(&self, opacity: Value) -> Value {
        json!([
            "interpolate",
            ["linear"],
            ["zoom"],
            self.zoom,
            0.0,
            self.zoom + 0.9,
            opacity
        ])
    }
}

fn tiers() -> [Tier; 3] {
    let first = json!(["match", class(), ["B", "P", "R", "W", "TFR"], true, false]);
    let second = json!(["match", class(), ["C", "MOA", "A", "TRSA"], true, false]);
    let rest = json!(["!", ["any", first, second]]);
    [
        Tier {
            name: "tier1",
            zoom: 5.0,
            filter: first,
        },
        Tier {
            name: "tier2",
            zoom: 6.6,
            filter: second,
        },
        Tier {
            name: "tier3",
            zoom: 8.0,
            filter: rest,
        },
    ]
}
