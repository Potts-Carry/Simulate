use super::*;
use crate::navdata::MapStylePresetId;
use std::collections::HashSet;

fn layers(preset: MapStylePresetId, cap_enabled: bool) -> Vec<Value> {
    AirspaceStyle {
        chart: AirspaceSymbologyStyle::for_preset(preset),
        paper: false,
        class_g: false,
        transition: true,
        restricted: true,
        military: true,
        cap_enabled,
        ..AirspaceStyle::default()
    }
    .layers("volumes")
}

fn layer<'a>(layers: &'a [Value], id: &str) -> &'a Value {
    layers.iter().find(|layer| layer["id"] == id).unwrap()
}

#[test]
fn airspace_passes_share_placement_and_only_open_walls_fade() {
    let tiled = layers(MapStylePresetId::Vfr, true);
    let selected = inspected_airspace_layers("pick");
    let inline = airspace_geojson_layers("overlay");
    let passes = [
        (&tiled, "airspace-volumes-vfr-tier1", true),
        (&selected, "inspected-airspace-volume", false),
        (&inline, "efb-airspace-volume", true),
    ];
    let original = &layer(&tiled, passes[0].1)["paint"];
    for (layers, id, patterned) in passes {
        let walls = &layer(layers, &format!("{id}-open"))["paint"];
        assert_eq!(walls["fill-extrusion-height"], 100_000.0);
        assert_eq!(walls["fill-extrusion-part"], "walls");
        assert_eq!(walls["fill-extrusion-translucent-profile"], "fade-top");
        assert_eq!(
            layer(layers, &format!("{id}-open-floor"))["paint"]["fill-extrusion-part"],
            "floor"
        );
        let shelves = &layer(layers, &format!("{id}-shelves"))["paint"];
        assert!(shelves["fill-extrusion-translucent-profile"].is_null());
        assert!(shelves["fill-extrusion-wall-profile"].is_null());
        let expected_pattern = patterned.then_some("airspace-pattern:soft-hex");
        assert_eq!(
            shelves["fill-extrusion-floor-pattern"].as_str(),
            expected_pattern
        );
        assert_eq!(
            shelves["fill-extrusion-wall-pattern"].as_str(),
            expected_pattern
        );
        assert_eq!(
            layer(layers, id)["paint"]["fill-extrusion-wall-pattern"].as_str(),
            expected_pattern
        );
        if patterned {
            assert_eq!(
                shelves["fill-extrusion-floor-pattern-lod"],
                json!([95.0, 3.0])
            );
        }
        assert!(walls["fill-extrusion-wall-pattern"].is_null());
        for key in [
            "fill-extrusion-base",
            "fill-extrusion-height",
            "fill-extrusion-base-datum",
            "fill-extrusion-height-datum",
        ] {
            assert_eq!(layer(layers, id)["paint"][key], original[key]);
            assert_eq!(shelves[key], original[key]);
        }
    }
    let tier2_shelves = &layer(&tiled, "airspace-volumes-vfr-tier2-shelves")["paint"];
    assert_eq!(
        tier2_shelves["fill-extrusion-floor-pattern"],
        "airspace-pattern:soft-hex"
    );
    assert_eq!(
        tier2_shelves["fill-extrusion-wall-pattern"],
        "airspace-pattern:soft-hex"
    );
}

#[test]
fn selected_airspace_suppresses_elevated_ground_fill_and_duplicate_patterns() {
    let selected = inspected_airspace_layers("pick");
    let fill = layer(&selected, "inspected-airspace-fill");
    assert_eq!(fill["filter"], json!(["has", "altitude_structure"]));

    for id in [
        "inspected-airspace-outline",
        "inspected-airspace-outline-casing",
    ] {
        let outline = layer(&selected, id);
        let width = outline["paint"]["line-width"].as_array().expect("case");
        let opacity = outline["paint"]["line-opacity"].as_array().expect("case");
        assert_eq!(width[0], "case");
        assert_eq!(opacity[0], "case");
        assert!(width[2].as_f64().unwrap() > width[3].as_f64().unwrap());
        assert!(opacity[2].as_f64().unwrap() > opacity[3].as_f64().unwrap());
    }

    assert!(
        !selected
            .iter()
            .any(|l| l["id"] == "inspected-airspace-volume-interior"
                || l["id"] == "inspected-airspace-volume-open-interior")
    );
}

#[test]
fn compile_time_underside_and_wall_profiles_map_every_variant() {
    for underside in [
        AirspaceUndersideProfile::SoftHex,
        AirspaceUndersideProfile::HexMesh,
        AirspaceUndersideProfile::StippleDots,
        AirspaceUndersideProfile::CrosshairTicks,
        AirspaceUndersideProfile::SquareGrid,
        AirspaceUndersideProfile::Plain,
    ] {
        for wall in [
            AirspaceWallProfile::SoftHex,
            AirspaceWallProfile::VerticalRibs,
            AirspaceWallProfile::AltitudeTicks,
            AirspaceWallProfile::EdgeBand,
            AirspaceWallProfile::Flat,
        ] {
            let layers = AirspaceStyle {
                underside_profile: underside,
                wall_profile: wall,
                ..AirspaceStyle::default()
            }
            .layers("volumes");
            let shelves = &layer(&layers, "airspace-volumes-vfr-tier1-shelves")["paint"];
            let expected_u = underside.pattern_spec().map(|s| s.image);
            let expected_w = wall.pattern_spec().map(|s| s.image);
            assert_eq!(shelves["fill-extrusion-floor-pattern"].as_str(), expected_u);
            assert_eq!(shelves["fill-extrusion-wall-pattern"].as_str(), expected_w);
            assert_eq!(
                layer(&layers, "airspace-volumes-vfr-tier1")["paint"]
                    ["fill-extrusion-wall-pattern"]
                    .as_str(),
                expected_w
            );
            assert!(
                layer(&layers, "airspace-volumes-vfr-tier1-open")["paint"]
                    ["fill-extrusion-wall-pattern"]
                    .is_null()
            );
            let imgs = required_airspace_pattern_images(underside, wall);
            for spec in [underside.pattern_spec(), wall.pattern_spec()]
                .into_iter()
                .flatten()
            {
                let img = imgs
                    .iter()
                    .find(|i| i.name == spec.image)
                    .expect("pattern image baked");
                assert!(img.sdf);
                assert_eq!(
                    img.rgba.len(),
                    (img.width as usize) * (img.height as usize) * 4
                );
            }
        }
    }
    for name in ALL_AIRSPACE_PATTERN_NAMES {
        let img = render_airspace_pattern_image(name).expect("named pattern renders");
        assert!(img.sdf && img.width > 0 && img.height > 0);
    }
}

#[test]
fn presets_keep_distinct_layers_and_controlled_callouts() {
    for preset in [
        MapStylePresetId::Vfr,
        MapStylePresetId::Briefing,
        MapStylePresetId::IfrLow,
        MapStylePresetId::IfrHigh,
    ] {
        let layers = layers(preset, false);
        let ids: HashSet<_> = layers
            .iter()
            .filter_map(|item| item["id"].as_str())
            .collect();
        assert_eq!(ids.len(), layers.len());
        assert_eq!(
            ids.contains("airspace-label-class-b"),
            matches!(preset, MapStylePresetId::Vfr | MapStylePresetId::Briefing)
        );
        assert!(ids.contains("airspace-label-sua"));
        assert!(layers.iter().all(|item| item["source"] == "volumes"));
    }
}

#[test]
fn the_boundary_of_a_selected_sector_keeps_the_colour_of_its_class_between_white_edges() {
    let selected = inspected_airspace_layers("pick");
    let place = |id: &str| {
        selected
            .iter()
            .position(|layer| layer["id"] == id)
            .expect(id)
    };
    let class_colour = &layer(&selected, "inspected-airspace-fill")["paint"]["fill-color"];
    assert_eq!(class_colour[0], "match");
    for (line, casing) in [
        (
            "inspected-airspace-outline",
            "inspected-airspace-outline-casing",
        ),
        (
            "inspected-airspace-rim-floor",
            "inspected-airspace-rim-floor-casing",
        ),
    ] {
        assert!(
            place(casing) < place(line),
            "the line lies on its white edges"
        );
        assert_eq!(&layer(&selected, line)["paint"]["line-color"], class_colour);
        assert_eq!(layer(&selected, casing)["paint"]["line-color"], "#ffffff");
    }
}

#[test]
fn plan_view_keeps_footprints_without_mutating_oblique_rim_layouts() {
    let tfr = graphic_tfr_layers("live");
    let selected = inspected_airspace_layers("pick");
    for (layers, lower, upper) in [
        (&tfr, "graphic-tfr-lower", "graphic-tfr-upper"),
        (
            &tfr,
            "graphic-tfr-lower-scheduled",
            "graphic-tfr-upper-scheduled",
        ),
        (
            &selected,
            "inspected-airspace-rim-floor",
            "inspected-airspace-rim-ceiling",
        ),
    ] {
        assert!(layer(layers, lower)["metadata"]["maplibre-rs:min-pitch"].is_null());
        let rim = layer(layers, upper);
        assert_eq!(rim["metadata"]["maplibre-rs:min-pitch"], 8.0);
        assert_ne!(rim["layout"]["visibility"], "none");
        assert!(rim["paint"]["line-elevation"].is_array());
    }
}

#[test]
fn surface_strokes_share_the_route_overlay_even_for_dashed_boundaries() {
    for (layers, ids) in [
        (
            layers(MapStylePresetId::Vfr, false),
            vec![
                "airspace-rim-surface-solid-tier1",
                "airspace-rim-sua-surface-solid-tier1",
                "airspace-rim-ceiling-dashed-surface",
            ],
        ),
        (
            graphic_tfr_layers("live"),
            vec![
                "graphic-tfr-lower",
                "graphic-tfr-lower-scheduled",
                "graphic-tfr-unverified",
            ],
        ),
        (
            inspected_airspace_layers("pick"),
            vec![
                "inspected-airspace-outline",
                "inspected-airspace-outline-casing",
            ],
        ),
        (airspace_geojson_layers("inline"), vec!["efb-airspace-line"]),
    ] {
        for id in ids {
            let stroke = layer(&layers, id);
            assert_eq!(
                stroke["metadata"]["maplibre-rs:terrain-structure"],
                "overlay"
            );
            assert!(stroke["paint"].get("line-elevation").is_none());
            assert_eq!(stroke["layout"]["line-join"], "round");
        }
    }
}

#[test]
fn airspace_labels_sit_in_bottom_volume_and_request_shelf_containment() {
    let all_layers = layers(MapStylePresetId::Vfr, false);
    for id in [
        "airspace-label-class-b",
        "airspace-label-class-c",
        "airspace-label-class-d",
        "airspace-label-sua",
    ] {
        let layout = &layer(&all_layers, id)["layout"];
        assert_eq!(layout["symbol-fit-polygon"], true, "{id} missing fit flag");
        assert!(
            layout["symbol-volume-base"].is_array(),
            "{id} missing volume base"
        );
        assert!(
            layout["symbol-volume-top"].is_array(),
            "{id} missing volume top"
        );
        let offset_str = layout["symbol-height-offset"].to_string();
        assert!(
            offset_str.contains("150.0")
                && offset_str.contains("180.0")
                && offset_str.contains("0.25"),
            "{id} anchor height not bottom-volume: {offset_str}"
        );
        assert!(
            !offset_str.contains("1524.0") && !offset_str.contains("0.5,"),
            "{id} still uses legacy midpoint/5000ft height: {offset_str}"
        );
    }
}
