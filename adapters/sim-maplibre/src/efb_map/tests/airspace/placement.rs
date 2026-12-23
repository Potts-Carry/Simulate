use super::*;
use flightdeck_map::airspace::style::graphic_tfr_layers;

fn height(layers: &[Value], id: &str, properties: &Value, terrain_m: f64) -> f64 {
    let layout = &layers.iter().find(|l| l["id"] == id).unwrap()["layout"];
    assert_eq!(layout["symbol-height-anchor"], "absolute");
    let tags = properties_from_json(Some(properties));
    let mut context = EvaluationContext::for_feature(11.0, &tags);
    context.elevation = terrain_m;
    expression::parse(&layout["symbol-height-offset"])
        .unwrap()
        .evaluate(&context)
        .unwrap()
        .to_json()
        .as_f64()
        .unwrap()
}

/// Where a label belongs in a sector, feet: a quarter of the way up, at most 180 m above the
/// floor. A sector without a ceiling carries it 150 m up.
fn label_ft(floor_ft: f64, ceiling_ft: Option<f64>) -> f64 {
    let up_m = ceiling_ft.map_or(150.0, |top| (0.25 * (top - floor_ft) * 0.3048).min(180.0));
    floor_ft + up_m / 0.3048
}

#[test]
fn callouts_follow_the_visible_sector_across_slices_terrain_and_datums() {
    let styles = tiled(false);
    let terrain_m = 304.8;
    let cases = [
        (
            "class-b",
            json!({"lower_ft":3000,"upper_ft":4000,"sector_upper_ft":7000,
            "source_lower_datum":"msl","sector_upper_datum":"msl"}),
            (3000., Some(7000.)),
        ),
        (
            "class-d",
            json!({"lower_ft":0,"upper_ft":2700,
            "source_lower_datum":"sfc","source_upper_datum":"msl"}),
            (1000., Some(2700.)),
        ),
        (
            "class-c",
            json!({"lower_ft":500,"upper_ft":3000,
            "source_lower_datum":"agl","source_upper_datum":"agl"}),
            (1500., Some(4000.)),
        ),
        (
            "sua",
            json!({"lower_m":0,"upper_ft":60000,
            "source_lower_datum":"sfc","source_upper_datum":"unl"}),
            (1000., None),
        ),
        (
            "sua",
            json!({"lower_ft":5000,"upper_ft":60000,"sector_upper_ft":60000,
            "source_lower_datum":"msl","upper_datum":"msl","sector_upper_datum":"unl"}),
            (5000., None),
        ),
        (
            "sua",
            json!({"lower_ft":18000,"upper_ft":60000,
            "source_lower_datum":"fl","source_upper_datum":"fl"}),
            (18000., Some(60000.)),
        ),
        (
            "sua",
            json!({"lower_ft":1200,"upper_ft":4500,"lower_min_agl_ft":1000,
            "source_lower_datum":"msl","source_upper_datum":"msl"}),
            (2000., Some(4500.)),
        ),
        (
            "sua",
            json!({"lower_ft":0,"upper_ft":4500,"upper_min_agl_ft":4000,
            "source_lower_datum":"sfc","source_upper_datum":"msl"}),
            (1000., Some(5000.)),
        ),
    ];
    for (id, p, (floor_ft, ceiling_ft)) in cases {
        let expected_ft = label_ft(floor_ft, ceiling_ft);
        let metres = height(&styles, &format!("airspace-label-{id}"), &p, terrain_m);
        assert!((metres / 0.3048 - expected_ft).abs() < 0.01, "{p} {metres}");
    }
}

#[test]
fn tfr_labels_and_rims_share_the_notam_datums() {
    let styles = graphic_tfr_layers("live");
    for (datum, ft, surface, floor_ft) in [
        ("sfc", 0, true, 1000.),
        ("agl", 0, true, 1000.),
        ("agl", 1200, false, 2200.),
        ("msl", 2000, false, 2000.),
        ("msl", 0, false, 1000.),
    ] {
        for status in ["ACTIVE", "SCHEDULED", "STALE", "CHECK NOTAM"] {
            let p = json!({"class":"TFR","tfr_status":status,"lower_ft":ft,
                "lower_datum":datum,"upper_ft":18000,"upper_datum":"fl"});
            let lines = selected(&styles, &p, "line");
            let known = matches!(status, "ACTIVE" | "SCHEDULED");
            let metres = height(&styles, "graphic-tfr-label", &p, 304.8);
            let expected = if known {
                label_ft(floor_ft, Some(18_000.))
            } else {
                1000.
            };
            assert!((metres / 0.3048 - expected).abs() < 0.01);
            let draped = lines
                .iter()
                .filter(|l| l["metadata"]["maplibre-rs:terrain-structure"] == "overlay")
                .count();
            assert_eq!(draped, usize::from(!known || surface));
            assert_eq!(lines.len(), if known { 2 } else { 1 });
        }
    }
}
