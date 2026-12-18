//! Corridor (`<DIST> <UNIT> EITHER SIDE OF ...`) extraction and exact Minkowski capsule union.

use super::{METERS_PER_NM, Tok, close_enough, is_ordinal_marker, parse_distance_at, parse_pos_at};
use crate::NmsLatLon;
use i_overlay::{core::fill_rule::FillRule, float::simplify::SimplifyShape};

const METERS_PER_DEG_LAT: f64 = 111_132.954;
const METERS_PER_DEG_LON_EQ: f64 = 111_319.491;
const MIN_CORRIDOR_HALF_WIDTH_M: f64 = 50.0;
const MAX_CORRIDOR_HALF_WIDTH_M: f64 = 50.0 * METERS_PER_NM;
const ENDCAP_SEGMENTS: usize = 36;

fn is_corridor_intro_word(tok: &str) -> bool {
    matches!(
        tok,
        "A" | "THE"
            | "STRAIGHT"
            | "LINE"
            | "LINES"
            | "CENTERLINE"
            | "CENTRELINE"
            | "CONNECTING"
            | "JOINING"
            | "FLW"
            | "FOLLOWING"
            | "POINT"
            | "POINTS"
            | "PT"
            | "PTS"
            | "OF"
            | "COORD"
            | "COORDS"
            | "COORDINATE"
            | "COORDINATES"
            | "FM"
            | "FROM"
            | "BTN"
            | "BETWEEN"
            | "DEFINED"
            | "AS"
            | ":"
            | "-"
            | "–"
            | "—"
            | ","
    )
}

fn is_corridor_connector(tok: &str) -> bool {
    matches!(
        tok,
        "-" | "–" | "—" | "," | "TO" | "AND" | "THEN" | "THENCE"
    ) || is_ordinal_marker(tok)
}

fn find_either_side_width(toks: &[Tok], idx: usize) -> Option<(f64, usize)> {
    let tok = toks.get(idx)?;
    if tok.raw != "EITHER" || toks.get(idx.saturating_add(1))?.raw != "SIDE" {
        return None;
    }
    for offset in 1..=2 {
        let start = idx.checked_sub(offset)?;
        if let Some((dist_m, len)) = parse_distance_at(toks, start)
            && start.saturating_add(len) == idx
            && (MIN_CORRIDOR_HALF_WIDTH_M..=MAX_CORRIDOR_HALF_WIDTH_M).contains(&dist_m)
        {
            return Some((dist_m, idx.saturating_add(2)));
        }
    }
    None
}

fn collect_polyline(toks: &[Tok], start: usize) -> (Vec<NmsLatLon>, usize) {
    let mut idx = start;
    if toks.get(idx).is_some_and(|t| t.raw == "OF") {
        idx = idx.saturating_add(1);
    }
    while let Some(tok) = toks.get(idx) {
        if parse_pos_at(toks, idx).is_some() {
            break;
        }
        if !is_corridor_intro_word(&tok.raw) {
            return (Vec::new(), idx);
        }
        idx = idx.saturating_add(1);
    }

    let mut pts: Vec<NmsLatLon> = Vec::new();
    while let Some(tok) = toks.get(idx) {
        if tok.raw == "(" {
            if let Some(close_rel) = toks
                .get(idx.saturating_add(1)..)
                .and_then(|rest| rest.iter().take(6).position(|t| t.raw == ")"))
            {
                idx = idx.saturating_add(close_rel).saturating_add(2);
                continue;
            }
            break;
        }
        if let Some((pt, consumed, break_after)) = parse_pos_at(toks, idx) {
            if !pts.last().is_some_and(|prev| close_enough(*prev, pt, 1e-5)) {
                pts.push(pt);
            }
            idx = idx.saturating_add(consumed);
            if break_after {
                break;
            }
            continue;
        }
        if is_corridor_connector(&tok.raw) {
            idx = idx.saturating_add(1);
            continue;
        }
        break;
    }
    (pts, idx)
}

fn to_local_m(pt: NmsLatLon, ref_lat: f64, ref_lon: f64, m_per_deg_lon: f64) -> (f64, f64) {
    let mut dlon = pt.lon - ref_lon;
    if dlon > 180.0 {
        dlon -= 360.0;
    } else if dlon < -180.0 {
        dlon += 360.0;
    }
    (
        dlon * m_per_deg_lon,
        (pt.lat - ref_lat) * METERS_PER_DEG_LAT,
    )
}

fn to_lon_lat(x: f64, y: f64, ref_lat: f64, ref_lon: f64, m_per_deg_lon: f64) -> [f64; 2] {
    [
        ref_lon + x / m_per_deg_lon,
        ref_lat + y / METERS_PER_DEG_LAT,
    ]
}

fn unit_normal_left(a: (f64, f64), b: (f64, f64)) -> Option<(f64, f64)> {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len = dx.hypot(dy);
    (len > 1.0).then_some((-dy / len, dx / len))
}

fn push_cw_arc(out: &mut Vec<[f64; 2]>, center: (f64, f64), start_n: (f64, f64), half_w: f64) {
    let start_angle = start_n.1.atan2(start_n.0);
    for step in 0..=ENDCAP_SEGMENTS {
        let theta = start_angle - core::f64::consts::PI * (step as f64 / ENDCAP_SEGMENTS as f64);
        out.push([
            center.0 + half_w * theta.cos(),
            center.1 + half_w * theta.sin(),
        ]);
    }
}

fn segment_capsule_xy(a: (f64, f64), b: (f64, f64), half_w: f64) -> Option<Vec<[f64; 2]>> {
    let n = unit_normal_left(a, b)?;
    let mut ring = Vec::with_capacity((ENDCAP_SEGMENTS.saturating_add(1)).saturating_mul(2));
    push_cw_arc(&mut ring, b, n, half_w);
    push_cw_arc(&mut ring, a, (-n.0, -n.1), half_w);
    Some(ring)
}

fn ring_area_abs(ring: &[[f64; 2]]) -> f64 {
    let Some(first) = ring.first().copied() else {
        return 0.0;
    };
    let mut sum = 0.0;
    for (idx, a) in ring.iter().copied().enumerate() {
        let b = ring.get(idx.saturating_add(1)).copied().unwrap_or(first);
        sum += a[0] * b[1] - b[0] * a[1];
    }
    (sum * 0.5).abs()
}

fn buffer_polyline(pts: &[NmsLatLon], half_w: f64) -> Option<Vec<[f64; 2]>> {
    if pts.len() < 2 {
        return None;
    }
    let first_pt = *pts.first()?;
    let ref_lat = pts.iter().map(|p| p.lat).sum::<f64>() / pts.len() as f64;
    let ref_lon = first_pt.lon;
    let m_per_deg_lon = (METERS_PER_DEG_LON_EQ * ref_lat.to_radians().cos().abs()).max(1_000.0);

    let local: Vec<(f64, f64)> = pts
        .iter()
        .map(|p| to_local_m(*p, ref_lat, ref_lon, m_per_deg_lon))
        .collect();
    let capsules: Vec<Vec<[f64; 2]>> = local
        .windows(2)
        .filter_map(|pair| match pair {
            [a, b] => segment_capsule_xy(*a, *b, half_w),
            _ => None,
        })
        .collect();
    if capsules.is_empty() {
        return None;
    }

    let shapes = capsules.simplify_shape(FillRule::NonZero);
    let outer = shapes
        .into_iter()
        .filter_map(|mut shape| shape.drain(..).next())
        .max_by(|a, b| ring_area_abs(a).total_cmp(&ring_area_abs(b)))?;

    let mut ring: Vec<[f64; 2]> = outer
        .into_iter()
        .map(|xy| to_lon_lat(xy[0], xy[1], ref_lat, ref_lon, m_per_deg_lon))
        .collect();
    if let (Some(first), Some(last)) = (ring.first().copied(), ring.last().copied())
        && first != last
    {
        ring.push(first);
    }
    (ring.len() >= 4).then_some(ring)
}

/// Extracts buffered closed polygon rings for `<DIST> <UNIT> EITHER SIDE OF ...` corridors.
pub(super) fn find_corridors(toks: &[Tok]) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    let mut idx = 0_usize;
    while idx < toks.len() {
        if let Some((half_w, after)) = find_either_side_width(toks, idx) {
            let (pts, end_idx) = collect_polyline(toks, after);
            if pts.len() >= 2
                && let Some(ring) = buffer_polyline(&pts, half_w)
            {
                out.push(ring);
            }
            idx = end_idx.max(idx.saturating_add(1));
            continue;
        }
        idx = idx.saturating_add(1);
    }
    out
}
