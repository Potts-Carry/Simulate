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

#[test]
fn callouts_follow_the_visible_sector_across_slices_terrain_and_datums() {
    let styles = tiled(false);
    let terrain_m = 304.8;
    let cases = [
        (
            "class-b",
            json!({"lower_ft":3000,"upper_ft":4000,"sector_upper_ft":7000,
            "source_lower_datum":"msl","sector_upper_datum":"msl"}),
            5000.,
        ),
        (
            "class-d",
            json!({"lower_ft":0,"upper_ft":2700,
            "source_lower_datum":"sfc","source_upper_datum":"msl"}),
            1850.,
        ),
        (
            "class-c",
            json!({"lower_ft":500,"upper_ft":3000,
            "source_lower_datum":"agl","source_upper_datum":"agl"}),
            2750.,
        ),
        (
            "sua",
            json!({"lower_m":0,"upper_ft":60000,
            "source_lower_datum":"sfc","source_upper_datum":"unl"}),
            6000.,
        ),
        (
            "sua",
            json!({"lower_ft":5000,"upper_ft":60000,"sector_upper_ft":60000,
            "source_lower_datum":"msl","upper_datum":"msl","sector_upper_datum":"unl"}),
            10000.,
        ),
        (
            "sua",
            json!({"lower_ft":18000,"upper_ft":60000,
            "source_lower_datum":"fl","source_upper_datum":"fl"}),
            39000.,
        ),
        (
            "sua",
            json!({"lower_ft":1200,"upper_ft":4500,"lower_min_agl_ft":1000,
            "source_lower_datum":"msl","source_upper_datum":"msl"}),
            3250.,
        ),
        (
            "sua",
            json!({"lower_ft":0,"upper_ft":4500,"upper_min_agl_ft":4000,
            "source_lower_datum":"sfc","source_upper_datum":"msl"}),
            3000.,
        ),
    ];
    for (id, p, expected_ft) in cases {
        let metres = height(&styles, &format!("airspace-label-{id}"), &p, terrain_m);
        assert!((metres / 0.3048 - expected_ft).abs() < 0.01, "{p} {metres}");
    }
}

#[test]
fn tfr_labels_and_rims_share_the_notam_datums() {
    let styles = graphic_tfr_layers("live");
    for (datum, ft, surface, middle) in [
        ("sfc", 0, true, 9500.),
        ("agl", 0, true, 9500.),
        ("agl", 1200, false, 10100.),
        ("msl", 2000, false, 10000.),
        ("msl", 0, false, 9500.),
    ] {
        for status in ["ACTIVE", "SCHEDULED", "STALE", "CHECK NOTAM"] {
            let p = json!({"class":"TFR","tfr_status":status,"lower_ft":ft,
                "lower_datum":datum,"upper_ft":18000,"upper_datum":"fl"});
            let lines = selected(&styles, &p, "line");
            let known = matches!(status, "ACTIVE" | "SCHEDULED");
            let metres = height(&styles, "graphic-tfr-label", &p, 304.8);
            let expected = if known { middle } else { 1000. };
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
