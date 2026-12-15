//! Geometry, altitude, passing-window, effective-time, and geodetic helpers for Leidos NGB.

use crate::models::{
    BriefingAltitudeDatum, BriefingAltitudeRange, BriefingEffectiveTime, BriefingGeometry,
    BriefingPassing,
};
use serde_json::Value;

const EARTH_RADIUS_NM: f64 = 3440.065;

/// Parses a `GeodeticGeometryWS` JSON object into a `BriefingGeometry`.
#[must_use]
pub fn parse_geometry(geom: Option<&Value>) -> Option<BriefingGeometry> {
    let map = geom?.as_object()?;
    if let Some(loc) = map.get("location").and_then(Value::as_object)
        && let (Some(lat), Some(lon)) = (
            double_value(loc.get("latitude")),
            double_value(loc.get("longitude")),
        )
    {
        return Some(BriefingGeometry::Point {
            latitude_deg: lat,
            longitude_deg: lon,
        });
    }
    let shapes = map.get("shape").and_then(Value::as_array)?;
    for shape in shapes {
        if let Some(parsed) = parse_shape(shape.as_object()?) {
            return Some(parsed);
        }
    }
    None
}

fn parse_shape(shape: &serde_json::Map<String, Value>) -> Option<BriefingGeometry> {
    if let Some(points) = shape.get("point").and_then(Value::as_array) {
        let mut ring = Vec::with_capacity(points.len());
        for pt in points {
            if let (Some(lat), Some(lon)) = (
                double_value(pt.get("latitude")),
                double_value(pt.get("longitude")),
            ) {
                ring.push([lon, lat]);
            }
        }
        if ring.len() >= 3 {
            return Some(BriefingGeometry::Polygon { ring_lon_lat: ring });
        }
        if let Some(&[lon, lat]) = ring.first() {
            return Some(BriefingGeometry::Point {
                latitude_deg: lat,
                longitude_deg: lon,
            });
        }
    }
    let center = shape.get("center").and_then(Value::as_object)?;
    let lat = double_value(center.get("latitude"))?;
    let lon = double_value(center.get("longitude"))?;
    let radius_nm = double_value(shape.get("radius")).unwrap_or(3.0);
    Some(BriefingGeometry::Circle {
        center_latitude_deg: lat,
        center_longitude_deg: lon,
        radius_nm,
    })
}

/// Parses UOA geometry (`{center, radius}` in metres at the top level, or standard shape fallback).
#[must_use]
pub fn parse_uoa_geometry(geom: Option<&Value>) -> Option<BriefingGeometry> {
    if let Some(map) = geom.and_then(Value::as_object)
        && let Some(center) = map.get("center").and_then(Value::as_object)
        && let (Some(lat), Some(lon), Some(radius_m)) = (
            double_value(center.get("latitude")),
            double_value(center.get("longitude")),
            double_value(map.get("radius")),
        )
    {
        return Some(BriefingGeometry::Circle {
            center_latitude_deg: lat,
            center_longitude_deg: lon,
            radius_nm: radius_m / 1852.0,
        });
    }
    parse_geometry(geom)
}

/// Returns `(latitude_deg, longitude_deg)` centroid of a `BriefingGeometry`.
#[must_use]
pub fn centroid(geometry: Option<&BriefingGeometry>) -> Option<(f64, f64)> {
    let geometry = geometry?;
    match geometry {
        BriefingGeometry::Point {
            latitude_deg,
            longitude_deg,
        } => Some((*latitude_deg, *longitude_deg)),
        BriefingGeometry::Circle {
            center_latitude_deg,
            center_longitude_deg,
            ..
        } => Some((*center_latitude_deg, *center_longitude_deg)),
        BriefingGeometry::Polygon { ring_lon_lat } => {
            if ring_lon_lat.is_empty() {
                return None;
            }
            let (mut sum_lat, mut sum_lon) = (0.0_f64, 0.0_f64);
            for &[lon, lat] in ring_lon_lat {
                sum_lat += lat;
                sum_lon += lon;
            }
            let count = ring_lon_lat.len() as f64;
            Some((sum_lat / count, sum_lon / count))
        }
    }
}

/// Closes a polygon ring or approximates a circle with `circle_segments` vertices in `[lon, lat]`.
#[must_use]
pub fn closed_polygon_ring_lon_lat(
    geometry: &BriefingGeometry,
    circle_segments: usize,
) -> Option<Vec<[f64; 2]>> {
    match geometry {
        BriefingGeometry::Point { .. } => None,
        BriefingGeometry::Polygon { ring_lon_lat } => {
            if ring_lon_lat.len() < 3 {
                return None;
            }
            let mut ring = ring_lon_lat.clone();
            if ring.first() != ring.last()
                && let Some(&first) = ring.first()
            {
                ring.push(first);
            }
            Some(ring)
        }
        BriefingGeometry::Circle {
            center_latitude_deg,
            center_longitude_deg,
            radius_nm,
        } => {
            let segments = circle_segments.max(8);
            let lat_rad = center_latitude_deg.to_radians();
            let dlat_deg = radius_nm / 60.0;
            let dlon_deg = (radius_nm / 60.0) / lat_rad.cos().abs().max(0.15);
            let mut ring = Vec::with_capacity(segments.wrapping_add(1));
            for step in 0..=segments {
                let theta = (step as f64 / segments as f64) * 2.0 * std::f64::consts::PI;
                let lon = center_longitude_deg + dlon_deg * theta.cos();
                let lat = center_latitude_deg + dlat_deg * theta.sin();
                ring.push([lon, lat]);
            }
            Some(ring)
        }
    }
}

/// Parses `altitudeRange` in numeric UOA form or G-AIRMET `conditionBase`/`conditionTop` form.
#[must_use]
pub fn parse_altitude(val: Option<&Value>) -> Option<BriefingAltitudeRange> {
    let dict = val?.as_object()?;
    let min_ft = double_value(dict.get("minimum"));
    let max_ft = double_value(dict.get("maximum"));
    if min_ft.is_some() || max_ft.is_some() {
        let is_agl = dict
            .get("qualifier")
            .and_then(Value::as_str)
            .is_some_and(|s| s.eq_ignore_ascii_case("AGL"));
        return Some(BriefingAltitudeRange {
            lower_ft: min_ft.map(|v| v.round() as i32),
            upper_ft: max_ft.map(|v| v.round() as i32),
            datum: if is_agl {
                BriefingAltitudeDatum::Agl
            } else {
                BriefingAltitudeDatum::Msl
            },
            lower_upper_ft: None,
        });
    }
    let cond_text = |key: &str| -> Option<String> {
        let obj = dict.get(key)?.as_object()?;
        let raw = obj
            .get("encodedText")
            .and_then(Value::as_str)
            .or_else(|| obj.get("plainText").and_then(Value::as_str))?;
        Some(raw.trim().to_ascii_uppercase())
    };
    let base = cond_text("conditionBase").map(|s| parse_hundreds(&s));
    let top = cond_text("conditionTop").map(|s| parse_hundreds(&s));
    let base_low = base.as_ref().and_then(|b| b.0);
    let top_low = top.as_ref().and_then(|t| t.0);
    if base_low.is_none() && top_low.is_none() {
        return None;
    }
    Some(BriefingAltitudeRange {
        lower_ft: base_low,
        upper_ft: top.as_ref().and_then(|t| t.1.or(t.0)),
        datum: BriefingAltitudeDatum::Msl,
        lower_upper_ft: base.and_then(|b| b.1),
    })
}

/// Parses `SFC` -> `(Some(0), None)`, `190` -> `(Some(19000), None)`, `050-090` -> `(Some(5000), Some(9000))`.
#[must_use]
pub fn parse_hundreds(raw: &str) -> (Option<i32>, Option<i32>) {
    let trimmed = raw.trim().to_ascii_uppercase();
    if trimmed == "SFC" || trimmed == "SURFACE" {
        return (Some(0), None);
    }
    let parts: Vec<&str> = trimmed.split('-').collect();
    let mut values = Vec::with_capacity(parts.len());
    for part in &parts {
        let Ok(v) = part.trim().parse::<i32>() else {
            return (None, None);
        };
        values.push(v.saturating_mul(100));
    }
    let Some(&first) = values.first() else {
        return (None, None);
    };
    let second = if values.len() > 1 {
        values.last().copied()
    } else {
        None
    };
    (Some(first), second)
}

/// Parses `ngbSummarizationInformation.passingInformation`.
#[must_use]
pub fn parse_passing(entry: &Value) -> Option<BriefingPassing> {
    let info = entry
        .get("ngbSummarizationInformation")?
        .get("passingInformation")?;
    let earliest = epoch_ms_to_secs(info.get("earliestPassingTime"))?;
    let latest = epoch_ms_to_secs(info.get("latestPassingTime"))?;
    let pos = |key: &str| -> (Option<f64>, Option<f64>) {
        let loc = info.get(key).and_then(|v| v.get("location"));
        (
            double_value(loc.and_then(|l| l.get("latitude"))),
            double_value(loc.and_then(|l| l.get("longitude"))),
        )
    };
    let e = pos("earliestPassingPosition");
    let l = pos("latestPassingPosition");
    let summary = info
        .get("flightAffectedBySummary")
        .and_then(Value::as_str)
        .map(decode_html_entities);
    Some(BriefingPassing {
        earliest,
        latest,
        earliest_latitude_deg: e.0,
        earliest_longitude_deg: e.1,
        latest_latitude_deg: l.0,
        latest_longitude_deg: l.1,
        summary,
    })
}

/// Parses `notamStartDate`/`notamEndDate` or `startTime`/`endTime` (epoch milliseconds -> seconds).
#[must_use]
pub fn parse_effective(val: Option<&Value>) -> Option<BriefingEffectiveTime> {
    let dict = val?;
    let start =
        epoch_ms_to_secs(dict.get("notamStartDate")).or_else(|| epoch_ms_to_secs(dict.get("startTime")));
    let end =
        epoch_ms_to_secs(dict.get("notamEndDate")).or_else(|| epoch_ms_to_secs(dict.get("endTime")));
    if start.is_none() && end.is_none() {
        return None;
    }
    Some(BriefingEffectiveTime { start, end })
}

fn epoch_ms_to_secs(raw: Option<&Value>) -> Option<f64> {
    let ms = double_value(raw)?;
    if ms > 0.0 {
        Some(ms / 1000.0)
    } else {
        None
    }
}

/// Extracts a finite `f64` from JSON number or numeric string.
#[must_use]
pub fn double_value(raw: Option<&Value>) -> Option<f64> {
    let val = raw?;
    if let Some(d) = val.as_f64() {
        return d.is_finite().then_some(d);
    }
    if let Some(s) = val.as_str()
        && let Ok(d) = s.trim().parse::<f64>()
    {
        return d.is_finite().then_some(d);
    }
    None
}

/// Decodes HTML entities and Leidos `_NL_` tokens and trims surrounding whitespace.
#[must_use]
pub fn decode_html_entities(raw: &str) -> String {
    raw.replace("&#176;", "°")
        .replace("&deg;", "°")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("_NL_", "\n")
        .trim()
        .to_owned()
}

/// Truncates `raw` cleanly by Unicode character count, appending an ellipsis if shortened.
#[must_use]
pub fn truncated(raw: &str, max_chars: usize) -> String {
    if raw.chars().count() <= max_chars {
        return raw.to_owned();
    }
    let take = max_chars.saturating_sub(1);
    let mut out: String = raw.chars().take(take).collect();
    out.push('…');
    out
}

/// Great-circle distance in NM and initial true bearing `[0, 360)` from `(lat1, lon1)` to `(lat2, lon2)`.
#[must_use]
pub fn great_circle_nm_and_bearing(
    lat1_deg: f64,
    lon1_deg: f64,
    lat2_deg: f64,
    lon2_deg: f64,
) -> (f64, f64) {
    let lat1 = lat1_deg.to_radians();
    let lon1 = lon1_deg.to_radians();
    let lat2 = lat2_deg.to_radians();
    let lon2 = lon2_deg.to_radians();
    let dlat = lat2 - lat1;
    let dlon = lon2 - lon1;
    let sin_dlat = (dlat * 0.5).sin();
    let sin_dlon = (dlon * 0.5).sin();
    let a = sin_dlat * sin_dlat + lat1.cos() * lat2.cos() * sin_dlon * sin_dlon;
    let c = 2.0 * a.clamp(0.0, 1.0).sqrt().atan2((1.0 - a).max(0.0).sqrt());
    let dist_nm = EARTH_RADIUS_NM * c;

    let y = dlon.sin() * lat2.cos();
    let x = lat1.cos() * lat2.sin() - lat1.sin() * lat2.cos() * dlon.cos();
    let brg = (y.atan2(x).to_degrees() + 360.0) % 360.0;
    (dist_nm, brg)
}
