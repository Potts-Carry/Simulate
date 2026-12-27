//! The map draws its symbols: the marks of airports, the altitude tags of airspaces and the
//! text of flight restrictions.

use serde_json::json;

use super::plan::sample_efb;
use crate::{
    ChartSymbologyInput, EfbDisplayMode, EfbMapSurface, MapAdapterError, SceneryEndpoints,
    efb_map::{
        plan_style::AERO_POINTS_SOURCE,
        style::{AIRSPACE_SOURCE, GRAPHIC_TFR_SOURCE, efb_style},
    },
};

/// The middle of the sample catalog, beside Newark's airport.
const CENTRE: [f64; 2] = [40.69, -74.17];

type Outcome = Result<(), MapAdapterError>;

/// The map at rest.
fn picture(efb: &mut EfbMapSurface) -> Result<Vec<u8>, MapAdapterError> {
    let symbology = ChartSymbologyInput {
        camera: efb.camera().spec(),
        viewport_px: [1, 1],
        ownship: Some(super::ownship(CENTRE[0], CENTRE[1], [0.0, 0.0])),
        runway: None,
        traffic: &[],
    };
    super::draw_to_rest(efb, &symbology)?;
    efb.read_active_rgba()
}

/// How many pixels change when the symbol layers over `source` are hidden.
fn pixels_of_symbols(efb: &mut EfbMapSurface, source: &str) -> Result<usize, MapAdapterError> {
    let with = picture(efb)?;
    hide_symbols(efb, |of| of == source)?;
    let without = picture(efb)?;
    Ok(changed(&with, &without))
}

/// Hides the symbol layers over the sources that `of` names.
pub(crate) fn hide_symbols(efb: &mut EfbMapSurface, of: impl Fn(&str) -> bool) -> Outcome {
    let empty = json!({ "type": "FeatureCollection", "features": [] });
    for layer in &efb_style(&SceneryEndpoints::catalog(0, 0), empty)?.layers {
        if layer.type_ == "symbol" && layer.source.as_deref().is_some_and(&of) {
            hide(efb, &layer.id)?;
        }
    }
    Ok(())
}

fn hide(efb: &mut EfbMapSurface, layer: &str) -> Outcome {
    efb.mutate(layer, |style| {
        style.set_layout_property(layer, "visibility", json!("none"))
    })
}

fn changed(a: &[u8], b: &[u8]) -> usize {
    let pixels = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
    pixels.filter(|(a, b)| a != b).count()
}

fn point(properties: &serde_json::Value) -> String {
    let at = [CENTRE[1] + 0.02, CENTRE[0] + 0.02];
    json!({ "type": "FeatureCollection", "features": [{
        "type": "Feature", "properties": properties,
        "geometry": { "type": "Point", "coordinates": at }
    }] })
    .to_string()
}

#[test]
fn airports_have_their_marks() -> Outcome {
    let Some(mut efb) = sample_efb() else {
        return Ok(());
    };
    efb.set_display_mode(EfbDisplayMode::ExpandedEfb);
    let drawn = pixels_of_symbols(&mut efb, AERO_POINTS_SOURCE)?;
    assert!(drawn > 50, "{drawn} pixels of airports");
    Ok(())
}

#[test]
fn flight_restrictions_have_their_text() -> Outcome {
    let Some(mut efb) = sample_efb() else {
        return Ok(());
    };
    efb.set_display_mode(EfbDisplayMode::ExpandedEfb);
    let notice = json!({
        "tfr_label": "TFR 3000", "tfr_status": "ACTIVE",
        "lower_ft": 0, "lower_datum": "sfc", "upper_ft": 3000, "upper_datum": "msl"
    });
    efb.set_geojson(GRAPHIC_TFR_SOURCE, &point(&notice))?;
    let drawn = pixels_of_symbols(&mut efb, GRAPHIC_TFR_SOURCE)?;
    assert!(drawn > 50, "{drawn} pixels of text");
    Ok(())
}

#[test]
fn airspaces_have_their_altitude_tags() -> Outcome {
    const TAG: &str = "test-tag";
    let Some(mut efb) = sample_efb() else {
        return Ok(());
    };
    efb.set_display_mode(EfbDisplayMode::ExpandedEfb);
    efb.set_airspace_geojson(&point(&json!({})))?;
    efb.mutate(TAG, |style| {
        let layer = json!({
            "id": TAG, "type": "symbol", "source": AIRSPACE_SOURCE,
            "layout": { "icon-image": "airspace_tag:B|dark|70|SFC", "icon-allow-overlap": true }
        });
        style.add_layer(layer, None)
    })?;
    let with = picture(&mut efb)?;
    hide(&mut efb, TAG)?;
    let drawn = changed(&with, &picture(&mut efb)?);
    assert!(drawn > 50, "{drawn} pixels of the tag");
    Ok(())
}
