//! Tile addressing, point-in-polygon, and GeoJSON outlines.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use flightbag_core::{AirspacePolygon, AltitudeDatum, VerticalLimit};
use flightdeck_ownship::error::FlightDeckError;
use world_core::GeodeticPosition;

use super::super::pmtiles::{CeilingSource, TerrainLimits};
use crate::tile_archive::pm_err;

pub(super) fn read_slice_at(
    file: &mut File,
    offset: u64,
    len: u64,
) -> Result<Vec<u8>, FlightDeckError> {
    let len_usize = usize::try_from(len).map_err(|e| pm_err(e.to_string()))?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| pm_err(e.to_string()))?;
    let mut buf = vec![0_u8; len_usize];
    file.read_exact(&mut buf)
        .map_err(|e| pm_err(e.to_string()))?;
    Ok(buf)
}

pub(super) fn mercator(lon_deg: f64, lat_deg: f64) -> [f64; 2] {
    let lat = lat_deg.clamp(-85.051_129, 85.051_129).to_radians();
    let y = (1.0 - lat.tan().asinh() / core::f64::consts::PI) * 0.5;
    [(lon_deg + 180.0) / 360.0, y]
}

pub(super) fn lon_lat_to_tile(lon_deg: f64, lat_deg: f64, zoom: u8) -> (u32, u32) {
    let n = f64::from(1_u32 << zoom.min(20));
    let [x_f, y_f] = mercator(lon_deg, lat_deg).map(|v| v * n);
    let max_i = (1_u32 << zoom.min(20)).saturating_sub(1);
    let tx = (x_f.floor() as i64).clamp(0, i64::from(max_i)) as u32;
    let ty = (y_f.floor() as i64).clamp(0, i64::from(max_i)) as u32;
    (tx, ty)
}

pub(in crate::airspace) fn point_in_polygons(
    polys: &[AirspacePolygon],
    lat_deg: f64,
    lon_deg: f64,
) -> bool {
    polys.iter().any(|poly| {
        point_in_ring(&poly.exterior, lat_deg, lon_deg)
            && !poly
                .interiors
                .iter()
                .any(|hole| point_in_ring(hole, lat_deg, lon_deg))
    })
}

fn point_in_ring(ring: &[GeodeticPosition], lat: f64, lon: f64) -> bool {
    if ring.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut prev = ring.last();
    for cur in ring {
        if let Some(p) = prev {
            let (yi, xi) = (cur.latitude_deg, cur.longitude_deg);
            let (yj, xj) = (p.latitude_deg, p.longitude_deg);
            if (yi > lat) != (yj > lat) {
                let x_hit = (xj - xi) * (lat - yi) / ((yj - yi) + 1e-18) + xi;
                if lon < x_hit {
                    inside = !inside;
                }
            }
        }
        prev = Some(cur);
    }
    inside
}

pub(in crate::airspace) fn polygons_centroid(polys: &[AirspacePolygon]) -> Option<(f64, f64)> {
    let ring = &polys.first()?.exterior;
    if ring.is_empty() {
        return None;
    }
    let c = ring.len() as f64;
    let lat = ring.iter().map(|p| p.latitude_deg).sum::<f64>() / c;
    let lon = ring.iter().map(|p| p.longitude_deg).sum::<f64>() / c;
    Some((lat, lon))
}

const METRES_PER_FOOT: f64 = 0.3048;

pub(in crate::airspace) struct OutlineGeoJsonProps<'a> {
    pub(in crate::airspace) class_code: &'a str,
    pub(in crate::airspace) lower: VerticalLimit,
    pub(in crate::airspace) upper: VerticalLimit,
    pub(in crate::airspace) terrain_limits: TerrainLimits,
    pub(in crate::airspace) ceiling_source: CeilingSource,
    pub(in crate::airspace) transition: Option<VerticalLimit>,
}

pub(in crate::airspace) fn polygons_to_outline_geojson(
    polys: &[&AirspacePolygon],
    props: OutlineGeoJsonProps<'_>,
) -> String {
    let escaped_cls = props.class_code.replace('\\', "\\\\").replace('"', "\\\"");
    let lower_m = f64::from(props.lower.value_ft) * METRES_PER_FOOT;
    let upper_m = f64::from(props.upper.value_ft) * METRES_PER_FOOT;
    let lower_datum = props.lower.datum.renderer_datum();
    let upper_datum = props.upper.datum.renderer_datum();
    let source_lower = props.lower.datum.tag();
    let source_upper = props.ceiling_source.tag(props.upper.datum);
    let display_m = props.transition.map_or(upper_m, |l| l.metres());
    let display_datum = props
        .transition
        .map_or(upper_datum, |l| l.datum.renderer_datum());
    let has_floor_rim = props.lower.datum != AltitudeDatum::Surface
        && !(props.lower.value_ft == 0 && lower_datum == "agl");
    let mut extra = format!(
        ",\"lower_exclusive\":{},\"upper_exclusive\":{}",
        props.lower.exclusive, props.upper.exclusive
    );
    for (role, clearance) in [
        ("lower", props.terrain_limits.lower_min_agl_ft),
        ("upper", props.terrain_limits.upper_min_agl_ft),
    ] {
        if let Some(ft) = clearance {
            extra.push_str(&format!(",\"{role}_min_agl_ft\":{ft}"));
        }
    }
    let out = format!(
        concat!(
            "{{\"type\":\"FeatureCollection\",\"features\":[{{\"type\":\"Feature\",\"properties\":{{",
            "\"class_code\":\"{0}\",\"class\":\"{0}\",\"part\":\"full\",",
            "\"lower_m\":{1:.2},\"upper_m\":{2:.2},\"lower_datum\":\"{3}\",\"upper_datum\":\"{4}\",",
            "\"source_lower_datum\":\"{5}\",\"source_upper_datum\":\"{6}\",",
            "\"display_upper_m\":{7:.2},\"display_upper_datum\":\"{8}\",\"has_floor_rim\":{9}{10}",
            "}},\"geometry\":{{\"type\":\"MultiPolygon\",\"coordinates\":["
        ),
        escaped_cls,
        lower_m,
        upper_m,
        lower_datum,
        upper_datum,
        source_lower,
        source_upper,
        display_m,
        display_datum,
        has_floor_rim,
        extra
    );
    finish_outline(out, polys)
}

/// ARB_SEG describes the horizontal boundary of a structure without numeric vertical limits.
pub(in crate::airspace) fn regional_outline(
    polys: &[&AirspacePolygon],
    class: &str,
    structure: &str,
) -> String {
    let props = serde_json::json!({
        "class_code":class, "class":class, "altitude_structure":structure
    });
    let out = format!(
        r#"{{"type":"FeatureCollection","features":[{{"type":"Feature","properties":{props},"geometry":{{"type":"MultiPolygon","coordinates":["#
    );
    finish_outline(out, polys)
}

fn finish_outline(mut out: String, polys: &[&AirspacePolygon]) -> String {
    for (pi, poly) in polys.iter().enumerate() {
        if pi > 0 {
            out.push(',');
        }
        out.push('[');
        append_ring_json(&mut out, &poly.exterior);
        for hole in &poly.interiors {
            out.push(',');
            append_ring_json(&mut out, hole);
        }
        out.push(']');
    }
    out.push_str("]}}]}");
    out
}

fn append_ring_json(out: &mut String, ring: &[GeodeticPosition]) {
    out.push('[');
    for (i, pt) in ring.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("[{:.5},{:.5}]", pt.longitude_deg, pt.latitude_deg));
    }
    if let (Some(first), Some(last)) = (ring.first(), ring.last())
        && ((first.latitude_deg - last.latitude_deg).abs() > 1e-6
            || (first.longitude_deg - last.longitude_deg).abs() > 1e-6)
    {
        out.push_str(&format!(
            ",[{:.5},{:.5}]",
            first.longitude_deg, first.latitude_deg
        ));
    }
    out.push(']');
}

pub(super) fn format_commas(n: i32) -> String {
    let abs = n.unsigned_abs();
    let prefix = if n < 0 { "-" } else { "" };
    if abs >= 1_000 {
        format!("{prefix}{},{:03}", abs / 1_000, abs % 1_000)
    } else {
        format!("{n}")
    }
}
