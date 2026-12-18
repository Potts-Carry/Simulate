//! Circle extraction from ICAO NOTAM Item E text (`RADIUS`, `RAD`, `RDO`, `WI`).

use super::{
    Tok, close_enough,
    coords::{parse_position, parse_position_pair},
    is_excluded_before, parse_distance_at, parse_pos_at,
};
use crate::NmsLatLon;

fn parse_distance_before_radius(toks: &[Tok], radius_idx: usize) -> Option<(f64, usize)> {
    for offset in 1..=2 {
        if let Some(start) = radius_idx.checked_sub(offset)
            && let Some((radius_m, len)) = parse_distance_at(toks, start)
            && start.saturating_add(len) == radius_idx
        {
            return Some((radius_m, start));
        }
    }
    // Handle `0.11NM (200M) RADIUS` where a parenthesized conversion precedes `RADIUS`.
    if let Some(close_idx) = radius_idx.checked_sub(1)
        && toks.get(close_idx).is_some_and(|t| t.raw == ")")
    {
        for offset in 1..=2 {
            if let Some(start) = close_idx.checked_sub(offset)
                && let Some((radius_m, len)) = parse_distance_at(toks, start)
                && start.saturating_add(len) == close_idx
                && let Some(open_idx) = start.checked_sub(1)
                && toks.get(open_idx).is_some_and(|t| t.raw == "(")
            {
                return Some((radius_m, open_idx));
            }
        }
    }
    None
}

fn is_circle_link_word(tok: &str) -> bool {
    matches!(
        tok,
        "OF" | "AT"
            | "ON"
            | "AROUND"
            | "FROM"
            | "CENTRED"
            | "CENTERED"
            | "CENTRE"
            | "CENTER"
            | "CENT"
            | "A"
            | "THE"
            | "CIRCLE"
            | "RADIUS"
            | "RAD"
            | "RDO"
            | "WITH"
            | "PSN"
            | "COORD"
            | "COORDS"
            | "COORDINATE"
            | "COORDINATES"
            | "POINT"
            | "POINTS"
            | "INTO"
            | "IN"
            | "GEO"
            | "AREA"
            | "BELOW"
            | "BY"
            | "AS"
            | "DEFINED"
            | ","
            | ":"
            | "="
            | "."
    )
}

fn scan_pos_forward(toks: &[Tok], start: usize, limit: usize) -> Option<NmsLatLon> {
    let mut i = start;
    let end = start.saturating_add(limit).min(toks.len());
    while i < end {
        if let Some((pos, _, _)) = parse_pos_at(toks, i) {
            return Some(pos);
        }
        let word = toks.get(i).map(|t| t.raw.as_str()).unwrap_or_default();
        if !is_circle_link_word(word) {
            return None;
        }
        i = i.saturating_add(1);
    }
    None
}

fn scan_pos_backward(toks: &[Tok], before: usize, limit: usize) -> Option<NmsLatLon> {
    let lower = before.saturating_sub(limit);
    let mut i = before;
    while i > lower {
        let prev = i.saturating_sub(1);
        if prev >= 2
            && toks
                .get(prev.saturating_sub(1))
                .is_some_and(|t| t.raw == "-")
            && let Some(pos) =
                parse_position_pair(&toks.get(prev.saturating_sub(2))?.raw, &toks.get(prev)?.raw)
        {
            return Some(pos);
        }
        if prev >= 1
            && let Some(pos) =
                parse_position_pair(&toks.get(prev.saturating_sub(1))?.raw, &toks.get(prev)?.raw)
        {
            return Some(pos);
        }
        if let Some(pos) = parse_position(&toks.get(prev)?.raw) {
            return Some(pos);
        }
        let word = toks.get(prev).map(|t| t.raw.as_str()).unwrap_or_default();
        if !is_circle_link_word(word) {
            return None;
        }
        i = prev;
    }
    None
}

fn push_unique_circle(out: &mut Vec<(NmsLatLon, f64)>, center: NmsLatLon, radius_m: f64) {
    let dup = out
        .iter()
        .any(|(c, r)| close_enough(*c, center, 1e-4) && (*r - radius_m).abs() < 1.0);
    if !dup {
        out.push((center, radius_m));
    }
}

fn is_arc_before(toks: &[Tok], start_idx: usize) -> bool {
    let lower = start_idx.saturating_sub(4);
    let mut i = start_idx;
    while i > lower {
        let prev = i.saturating_sub(1);
        let Some(tok) = toks.get(prev) else {
            break;
        };
        if tok.break_after || tok.raw == ";" {
            break;
        }
        if tok.raw == "ARC" {
            return true;
        }
        i = prev;
    }
    false
}

/// Extracts all unique `(center, radius_m)` circles from tokenized Item E text,
/// skipping excluded (`EXC`/`EXCLUDING`/`EXCEPT`) and `ARC` clauses.
pub(super) fn find_circles(toks: &[Tok]) -> Vec<(NmsLatLon, f64)> {
    let mut out = Vec::new();
    for (idx, tok) in toks.iter().enumerate() {
        if matches!(tok.raw.as_str(), "RADIUS" | "RAD" | "RDO") {
            if is_excluded_before(toks, idx) {
                continue;
            }
            if let Some((radius_m, dist_start)) = parse_distance_before_radius(toks, idx) {
                if is_arc_before(toks, dist_start) {
                    continue;
                }
                if let Some(center) = scan_pos_forward(toks, idx.saturating_add(1), 8) {
                    push_unique_circle(&mut out, center, radius_m);
                    continue;
                }
                if let Some(center) = scan_pos_backward(toks, dist_start, 10) {
                    push_unique_circle(&mut out, center, radius_m);
                    continue;
                }
            }
            if is_arc_before(toks, idx) {
                continue;
            }
            let mut after = idx.saturating_add(1);
            if toks
                .get(after)
                .is_some_and(|t| matches!(t.raw.as_str(), "OF" | ":" | "="))
            {
                after = after.saturating_add(1);
            }
            if let Some((radius_m, len)) = parse_distance_at(toks, after) {
                if let Some(center) = scan_pos_forward(toks, after.saturating_add(len), 8) {
                    push_unique_circle(&mut out, center, radius_m);
                    continue;
                }
                if let Some(center) = scan_pos_backward(toks, idx, 10) {
                    push_unique_circle(&mut out, center, radius_m);
                    continue;
                }
            }
        }
        if matches!(tok.raw.as_str(), "WITHIN" | "WI")
            && !is_excluded_before(toks, idx)
            && let Some((radius_m, len)) = parse_distance_at(toks, idx.saturating_add(1))
            && let Some(center) =
                scan_pos_forward(toks, idx.saturating_add(1).saturating_add(len), 8)
        {
            push_unique_circle(&mut out, center, radius_m);
        }
    }
    out
}
