//! Order-independent parser for FAA/ICAO runway closures, declared distances, and wingspan limits.

use super::ParsedClosureExtent;
use crate::models::{BriefingAttentionItem, BriefingHazardCategory, BriefingRunwaySegment};

/// Declared operational distances parsed for a single runway end (`None` = undeclared, `Some(0)` = explicit zero).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EndDeclaredDistances {
    /// Takeoff Run Available (ft).
    pub tora_ft: Option<i32>,
    /// Takeoff Distance Available (ft).
    pub toda_ft: Option<i32>,
    /// Accelerate-Stop Distance Available (ft).
    pub asda_ft: Option<i32>,
    /// Landing Distance Available (ft).
    pub lda_ft: Option<i32>,
}

/// All runway directives extracted from a single NOTAM.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunwayNotamDirective {
    /// Primary paired or single-end targets mentioned (`"11/29"`, `"11"`, `"29"`).
    pub targets: Vec<String>,
    /// True when the NOTAM closes an entire paired runway (`CLSD`, not partial/crossing/op-only/wingspan).
    pub whole_closed: bool,
    /// Specific single ends closed (`RWY 29 CLSD`).
    pub closed_ends: Vec<String>,
    /// Specific ends closed to takeoff (`RWY 29 CLSD TO TKOF`).
    pub takeoff_closed_ends: Vec<String>,
    /// Specific ends closed to landing (`RWY 29 CLSD TO LDG`).
    pub landing_closed_ends: Vec<String>,
    /// Partial closures `(side, length_ft)` (e.g. `("E", 1090)`).
    pub partial_closures: Vec<(String, i32)>,
    /// Per-target declared distances `(normalized_target, distances)`.
    pub declared_by_target: Vec<(String, EndDeclaredDistances)>,
    /// Per-target wingspan limit in feet `(normalized_target, max_wingspan_ft)`.
    pub wingspan_limits: Vec<(String, i32)>,
    /// True when a target has an unparsed aircraft restriction (`CLSD TO ACFT ...` without wingspan limit).
    pub unparsed_restriction_targets: Vec<String>,
}

/// Normalizes a single runway end designator by stripping leading zeros (`"04R"` -> `"4R"`).
#[must_use]
pub fn normalize_runway_end(raw: &str) -> String {
    let up = raw.trim().to_ascii_uppercase();
    let trimmed = up.trim_start_matches('0');
    if trimmed.is_empty() || !trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        up
    } else {
        trimmed.to_owned()
    }
}

/// True when `token` (`"11/29"` or `"04R/22L"` or `"11"`) matches a surveyed segment.
#[must_use]
pub fn runway_matches_segment(token: &str, seg: &BriefingRunwaySegment) -> bool {
    let ea = normalize_runway_end(&seg.end_a);
    let eb = normalize_runway_end(&seg.end_b);
    if let Some((a, b)) = token.split_once('/') {
        let na = normalize_runway_end(a);
        let nb = normalize_runway_end(b);
        return (ea == na && eb == nb) || (ea == nb && eb == na);
    }
    let single = normalize_runway_end(token);
    ea == single || eb == single
}

/// Parses all runway closure, declared-distance, and wingspan directives from one NOTAM item.
#[must_use]
pub fn parse_runway_notam_directives(item: &BriefingAttentionItem) -> RunwayNotamDirective {
    let is_rwy_notam = item.notam_keyword.as_deref() == Some("RWY")
        || item.category == BriefingHazardCategory::ClosedUnsafeNotam
        || has_rwy_operational_keywords(&item.encoded_text)
        || has_rwy_operational_keywords(&item.plain_text);
    if !is_rwy_notam {
        return RunwayNotamDirective::default();
    }
    let mut primary = parse_directives_text(&item.encoded_text);
    if !item.plain_text.trim().is_empty() && item.plain_text.trim() != item.encoded_text.trim() {
        let secondary = parse_directives_text(&item.plain_text);
        merge_secondary_directives(&mut primary, secondary);
    }
    primary
}

/// Legacy compatibility helper returning closure token & extent for map line placement.
#[must_use]
pub fn parse_closure_for_map(
    item: &BriefingAttentionItem,
) -> Option<(String, ParsedClosureExtent)> {
    let upper = item.encoded_text.to_ascii_uppercase();
    if upper.contains("CLSD TO XNG") || upper.contains("CLSD TO TAXI") {
        return None;
    }
    let dir = parse_runway_notam_directives(item);
    let paired_tok = dir.targets.iter().find(|t| t.contains('/'))?.clone();
    if let Some((side, length_ft)) = dir.partial_closures.first() {
        return Some((
            paired_tok,
            ParsedClosureExtent::Partial {
                side: side.clone(),
                length_ft: *length_ft,
            },
        ));
    }
    if dir.whole_closed {
        return Some((paired_tok, ParsedClosureExtent::Whole));
    }
    None
}

fn has_rwy_operational_keywords(text: &str) -> bool {
    let up = text.to_ascii_uppercase();
    (up.contains("RWY ") || up.contains("RUNWAY "))
        && (up.contains("TORA")
            || up.contains("TODA")
            || up.contains("ASDA")
            || up.contains("LDA")
            || up.contains("DECLARED DIST")
            || up.contains("WINGSPAN")
            || up.contains("CLSD")
            || up.contains("CLOSED"))
}

fn parse_directives_text(raw: &str) -> RunwayNotamDirective {
    let upper = raw.to_ascii_uppercase();
    let tokens: Vec<String> = upper
        .split(|c: char| c.is_whitespace() || matches!(c, ':' | '='))
        .map(clean_token)
        .filter(|s| !s.is_empty())
        .collect();
    let mut dir = RunwayNotamDirective::default();
    let mut current_target: Option<String> = None;
    let mut idx = 0usize;

    while let Some(tok) = tokens.get(idx) {
        if matches!(tok.as_str(), "RWY" | "RWYS" | "RUNWAY" | "RUNWAYS")
            && let Some(next_tok) = tokens.get(idx.wrapping_add(1))
            && is_runway_designator(next_tok)
        {
            let norm = normalize_target(next_tok);
            push_unique(&mut dir.targets, norm.clone());
            current_target = Some(norm);
            idx = idx.wrapping_add(2);
            continue;
        }
        let target = current_target
            .clone()
            .or_else(|| dir.targets.first().cloned());
        if let Some(ref t) = target {
            if let Some(step) = try_parse_declared_metric(&tokens, idx, t, &mut dir) {
                idx = idx.wrapping_add(step);
                continue;
            }
            if let Some(step) = try_parse_wingspan_limit(&tokens, idx, t, &mut dir) {
                idx = idx.wrapping_add(step);
                continue;
            }
            try_parse_closure_clause(&tokens, idx, t, &mut dir);
        }
        idx = idx.wrapping_add(1);
    }
    dir
}

fn merge_secondary_directives(primary: &mut RunwayNotamDirective, secondary: RunwayNotamDirective) {
    for t in secondary.targets {
        push_unique(&mut primary.targets, t);
    }
    for pair in secondary.partial_closures {
        if !primary.partial_closures.contains(&pair) {
            primary.partial_closures.push(pair);
        }
    }
    for (target, d) in secondary.declared_by_target {
        upsert_declared(&mut primary.declared_by_target, &target, d);
    }
    for (target, lim) in secondary.wingspan_limits {
        upsert_min_wingspan(&mut primary.wingspan_limits, &target, lim);
    }
    let has_specific_constraints =
        !primary.partial_closures.is_empty() || !primary.declared_by_target.is_empty();
    if !has_specific_constraints && secondary.whole_closed {
        primary.whole_closed = true;
    }
}

fn try_parse_declared_metric(
    tokens: &[String],
    idx: usize,
    target: &str,
    dir: &mut RunwayNotamDirective,
) -> Option<usize> {
    let tok = tokens.get(idx)?.as_str();
    let kind = match tok {
        "TORA" | "TODA" | "ASDA" | "LDA" => tok,
        _ => return None,
    };
    let val_idx = idx.wrapping_add(1);
    let next_tok = tokens.get(val_idx)?;
    if matches!(
        next_tok.as_str(),
        "NIL" | "NA" | "N/A" | "NONE" | "UNUSABLE"
    ) {
        apply_declared_metric(dir, target, kind, 0);
        return Some(2);
    }
    if next_tok == "NOT"
        && tokens
            .get(val_idx.wrapping_add(1))
            .is_some_and(|w| matches!(w.as_str(), "AVBL" | "AVAILABLE" | "AUTHORIZED"))
    {
        apply_declared_metric(dir, target, kind, 0);
        return Some(3);
    }
    let (ft, consumed) = parse_distance_tokens(tokens, val_idx)?;
    apply_declared_metric(dir, target, kind, ft);
    Some(1usize.wrapping_add(consumed))
}

fn apply_declared_metric(dir: &mut RunwayNotamDirective, target: &str, kind: &str, ft: i32) {
    let mut patch = EndDeclaredDistances::default();
    match kind {
        "TORA" => patch.tora_ft = Some(ft),
        "TODA" => patch.toda_ft = Some(ft),
        "ASDA" => patch.asda_ft = Some(ft),
        _ => patch.lda_ft = Some(ft),
    }
    upsert_declared(&mut dir.declared_by_target, target, patch);
}

fn upsert_declared(
    list: &mut Vec<(String, EndDeclaredDistances)>,
    target: &str,
    patch: EndDeclaredDistances,
) {
    if let Some((_, existing)) = list.iter_mut().find(|(t, _)| t == target) {
        existing.tora_ft = min_opt(existing.tora_ft, patch.tora_ft);
        existing.toda_ft = min_opt(existing.toda_ft, patch.toda_ft);
        existing.asda_ft = min_opt(existing.asda_ft, patch.asda_ft);
        existing.lda_ft = min_opt(existing.lda_ft, patch.lda_ft);
    } else {
        list.push((target.to_owned(), patch));
    }
}

fn try_parse_wingspan_limit(
    tokens: &[String],
    idx: usize,
    target: &str,
    dir: &mut RunwayNotamDirective,
) -> Option<usize> {
    let tok = tokens.get(idx)?.as_str();
    if !matches!(tok, "WINGSPAN" | "W/S") {
        return None;
    }
    let look_end = idx.wrapping_add(7).min(tokens.len());
    for scan in idx.wrapping_add(1)..look_end {
        let cur = tokens.get(scan).map(String::as_str).unwrap_or("");
        let stripped = cur.trim_start_matches(['>', '<']);
        if !stripped.is_empty()
            && let Some((ft, consumed)) =
                parse_distance_str_and_unit(stripped, tokens.get(scan.wrapping_add(1)))
            && ft > 0
            && ft < 1_000
        {
            upsert_min_wingspan(&mut dir.wingspan_limits, target, ft);
            return Some(scan.saturating_sub(idx).wrapping_add(consumed));
        }
    }
    None
}

fn upsert_min_wingspan(list: &mut Vec<(String, i32)>, target: &str, limit_ft: i32) {
    if let Some((_, existing)) = list.iter_mut().find(|(t, _)| t == target) {
        *existing = (*existing).min(limit_ft);
    } else {
        list.push((target.to_owned(), limit_ft));
    }
}

fn try_parse_closure_clause(
    tokens: &[String],
    idx: usize,
    target: &str,
    dir: &mut RunwayNotamDirective,
) {
    let tok = tokens.get(idx).map(String::as_str).unwrap_or("");
    if !matches!(tok, "CLSD" | "CLOSED") {
        return;
    }
    if let Some(partial) = find_preceding_partial(tokens, idx) {
        if !dir.partial_closures.contains(&partial) {
            dir.partial_closures.push(partial);
        }
        return;
    }
    let after = slice_upper_window(tokens, idx.wrapping_add(1), 8);
    if after.contains("TO XNG") || after.contains("FOR XNG") || after.contains("TO TAXI") {
        return;
    }
    if after.contains("WINGSPAN") || after.contains("W/S") {
        return;
    }
    let tkof_only = after.contains("TKOF") || after.contains("TAKEOFF") || after.contains("DEP");
    let ldg_only = after.contains("LDG") || after.contains("LANDING") || after.contains("ARR");
    if tkof_only || ldg_only {
        if tkof_only {
            push_unique(&mut dir.takeoff_closed_ends, target.to_owned());
        }
        if ldg_only {
            push_unique(&mut dir.landing_closed_ends, target.to_owned());
        }
        return;
    }
    if after.contains("TO ACFT") || after.contains("TO AIRCRAFT") || after.starts_with("EXC ") {
        push_unique(&mut dir.unparsed_restriction_targets, target.to_owned());
        return;
    }
    if target.contains('/') {
        dir.whole_closed = true;
    } else {
        push_unique(&mut dir.closed_ends, target.to_owned());
    }
}

fn find_preceding_partial(tokens: &[String], clsd_idx: usize) -> Option<(String, i32)> {
    let start = clsd_idx.saturating_sub(4);
    for i in start..clsd_idx {
        let raw_side = tokens.get(i).map(String::as_str).unwrap_or("");
        if let Some(side) = normalize_cardinal_side(raw_side)
            && let Some((len_ft, _)) = parse_distance_tokens(tokens, i.wrapping_add(1))
            && len_ft > 0
        {
            return Some((side.to_owned(), len_ft));
        }
    }
    None
}

fn parse_distance_tokens(tokens: &[String], idx: usize) -> Option<(i32, usize)> {
    let tok = tokens.get(idx)?;
    parse_distance_str_and_unit(tok, tokens.get(idx.wrapping_add(1)))
}

fn parse_distance_str_and_unit(tok: &str, next: Option<&String>) -> Option<(i32, usize)> {
    let cleaned = tok.replace(',', "");
    if let Some(num_str) = cleaned.strip_suffix("FT")
        && let Ok(val) = num_str.parse::<f64>()
    {
        return Some((val.round() as i32, 1));
    }
    if let Some(num_str) = cleaned.strip_suffix('M')
        && let Ok(val) = num_str.parse::<f64>()
    {
        return Some(((val * 3.280_84).round() as i32, 1));
    }
    let val = cleaned.parse::<f64>().ok()?;
    let next_str = next.map(|s| s.as_str()).unwrap_or("");
    if matches!(next_str, "M" | "METERS" | "METRES") {
        return Some(((val * 3.280_84).round() as i32, 2));
    }
    if matches!(next_str, "FT" | "FEET") {
        return Some((val.round() as i32, 2));
    }
    Some((val.round() as i32, 1))
}

fn clean_token(raw: &str) -> String {
    raw.trim_matches([',', ';', ':', '.', '(', ')']).to_owned()
}

fn slice_upper_window(tokens: &[String], start: usize, count: usize) -> String {
    let end = start.saturating_add(count).min(tokens.len());
    tokens
        .get(start..end)
        .map(|s| s.join(" "))
        .unwrap_or_default()
}

fn normalize_cardinal_side(tok: &str) -> Option<&'static str> {
    match tok {
        "N" | "NORTH" => Some("N"),
        "S" | "SOUTH" => Some("S"),
        "E" | "EAST" => Some("E"),
        "W" | "WEST" => Some("W"),
        "NE" | "NORTHEAST" => Some("NE"),
        "NW" | "NORTHWEST" => Some("NW"),
        "SE" | "SOUTHEAST" => Some("SE"),
        "SW" | "SOUTHWEST" => Some("SW"),
        _ => None,
    }
}

fn normalize_target(tok: &str) -> String {
    if let Some((a, b)) = tok.split_once('/') {
        format!("{}/{}", normalize_runway_end(a), normalize_runway_end(b))
    } else {
        normalize_runway_end(tok)
    }
}

fn is_runway_designator(tok: &str) -> bool {
    if let Some((a, b)) = tok.split_once('/') {
        return is_single_end(a) && is_single_end(b);
    }
    is_single_end(tok)
}

fn is_single_end(tok: &str) -> bool {
    let len = tok.len();
    if !(1..=3).contains(&len) {
        return false;
    }
    let digit_len = if tok
        .as_bytes()
        .last()
        .is_some_and(|b| matches!(b, b'L' | b'R' | b'C'))
    {
        len.saturating_sub(1)
    } else {
        len
    };
    let Some(digits) = tok.get(0..digit_len) else {
        return false;
    };
    let Ok(num) = digits.parse::<u8>() else {
        return false;
    };
    (1..=36).contains(&num)
}

fn push_unique(vec: &mut Vec<String>, val: String) {
    if !vec.contains(&val) {
        vec.push(val);
    }
}

pub(super) fn min_opt(a: Option<i32>, b: Option<i32>) -> Option<i32> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}
