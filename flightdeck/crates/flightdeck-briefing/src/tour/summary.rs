//! Tier-0 prioritization, weather cluster builders, and compact (`<= 1,100 chars`) Fact Sheet.

use crate::models::{
    BriefingCameraPreset, BriefingFlightPhase, BriefingHazardCategory, BriefingProjectedItem,
    BriefingSeverity, BriefingTourStop,
};
use crate::ngb::geometry::truncated;
use crate::ngb::notam::same_airport;
use crate::runway::{
    BriefingRunwayAdequacy, is_runway_closure_item, is_special_security_airspace,
    is_tier0_projected,
};
use crate::tour::chapters::{
    bounds_for_projected, build_sub_highlight_labels, center_from_bounds, collect_cluster_badges,
};

/// Builds the North-Up Regional Surface Weather chapter from non-VFR METARs and key-airport TAFs.
#[must_use]
pub fn make_surface_wx_stop(
    items: &[&BriefingProjectedItem],
    key_airports: &[String],
) -> BriefingTourStop {
    let bounds = bounds_for_projected(items);
    let max_sev = items
        .iter()
        .map(|p| p.item.severity)
        .min()
        .unwrap_or(BriefingSeverity::Advisory);
    let (lifr, ifr, mvfr) = collect_wx_categories(items, key_airports);
    let mut parts = Vec::new();
    if !lifr.is_empty() {
        parts.push(format!("LIFR: {}", lifr.join(", ")));
    }
    if !ifr.is_empty() {
        parts.push(format!("IFR: {}", ifr.join(", ")));
    }
    if !mvfr.is_empty() {
        parts.push(format!("MVFR: {}", mvfr.join(", ")));
    }
    let takeaway = if parts.is_empty() {
        format!(
            "Surface METAR/TAF overview across {} stations.",
            items.len()
        )
    } else {
        truncated(&parts.join(" \u{00b7} "), 220)
    };
    let center = center_from_bounds(bounds, items.first().copied());
    BriefingTourStop {
        id: "wx-surface-overview".to_owned(),
        phase: BriefingFlightPhase::Enroute,
        title: format!("Regional Surface Weather ({} stations)", items.len()),
        pilot_takeaway: takeaway,
        item_ids: items.iter().map(|p| p.item.id.clone()).collect(),
        max_severity: max_sev,
        factual_badges: build_wx_badges(&lifr, &ifr, &mvfr),
        focus_latitude_deg: center.map(|c| c.0),
        focus_longitude_deg: center.map(|c| c.1),
        focus_radius_nm: Some(45.0),
        preferred_bearing_deg: None,
        camera_preset: BriefingCameraPreset::WeatherWide,
        along_track_nm: items
            .iter()
            .filter_map(|p| p.along_track_nm)
            .min_by(f64::total_cmp),
        focus_bounds: bounds,
        force_north_up: true,
        sub_highlight_labels: build_sub_highlight_labels(items),
    }
}

/// Builds a grouped North-Up weather advisory chapter (`SIGMET`/`UUA` or `AIRMET`/`G-AIRMET`).
#[must_use]
pub fn make_advisory_group_stop(
    id: &str,
    title: &str,
    items: &[&BriefingProjectedItem],
) -> BriefingTourStop {
    let bounds = bounds_for_projected(items);
    let center = center_from_bounds(bounds, items.first().copied());
    let max_sev = items
        .iter()
        .map(|p| p.item.severity)
        .min()
        .unwrap_or(BriefingSeverity::Caution);
    let summary_list: Vec<String> = items
        .iter()
        .take(3)
        .map(|p| truncated(&p.item.title, 36))
        .collect();
    BriefingTourStop {
        id: id.to_owned(),
        phase: BriefingFlightPhase::Enroute,
        title: format!("{title} ({})", items.len()),
        pilot_takeaway: truncated(&summary_list.join("; "), 210),
        item_ids: items.iter().map(|p| p.item.id.clone()).collect(),
        max_severity: max_sev,
        factual_badges: collect_cluster_badges(items),
        focus_latitude_deg: center.map(|c| c.0),
        focus_longitude_deg: center.map(|c| c.1),
        focus_radius_nm: Some(50.0),
        preferred_bearing_deg: None,
        camera_preset: BriefingCameraPreset::WeatherWide,
        along_track_nm: items
            .iter()
            .filter_map(|p| p.along_track_nm)
            .min_by(f64::total_cmp),
        focus_bounds: bounds,
        force_north_up: true,
        sub_highlight_labels: build_sub_highlight_labels(items),
    }
}

fn collect_wx_categories(
    items: &[&BriefingProjectedItem],
    key_airports: &[String],
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut lifr = Vec::new();
    let mut ifr = Vec::new();
    let mut mvfr = Vec::new();
    for &p in items {
        if p.item.category != BriefingHazardCategory::Metar {
            continue;
        }
        let tag = if key_airports.iter().any(|k| same_airport(k, &p.item.code)) {
            format!("{} ({})", p.item.code, truncated(&p.item.summary, 28))
        } else {
            p.item.code.clone()
        };
        match p.item.flight_category.as_deref() {
            Some("LIFR") => lifr.push(tag),
            Some("IFR") => ifr.push(tag),
            Some("MVFR") => mvfr.push(tag),
            _ => {}
        }
    }
    (lifr, ifr, mvfr)
}

fn build_wx_badges(lifr: &[String], ifr: &[String], mvfr: &[String]) -> Vec<String> {
    let mut b = vec!["WX OVERVIEW".to_owned(), "NORTH-UP".to_owned()];
    if !lifr.is_empty() {
        b.push(format!("LIFR x{}", lifr.len()));
    }
    if !ifr.is_empty() {
        b.push(format!("IFR x{}", ifr.len()));
    }
    if !mvfr.is_empty() {
        b.push(format!("MVFR x{}", mvfr.len()));
    }
    b
}

/// Builds a hard-capped (`<= 1,100 chars`) executive fact sheet for small-model Q&A prompts.
#[must_use]
pub fn build_fact_sheet(
    title: &str,
    projected: &[BriefingProjectedItem],
    key_airports: &[String],
    adequacy: &[BriefingRunwayAdequacy],
) -> String {
    let tfr_lines: Vec<String> = projected
        .iter()
        .filter(|p| is_special_security_airspace(&p.item))
        .take(6)
        .map(|p| format!("{} ({})", p.item.id, truncated(&p.item.summary, 52)))
        .collect();
    let rwy_lines: Vec<String> = projected
        .iter()
        .filter(|p| {
            let up = p.item.encoded_text.to_ascii_uppercase();
            p.item.category == BriefingHazardCategory::ClosedUnsafeNotam
                || is_runway_closure_item(&p.item, &up)
        })
        .take(6)
        .map(|p| format!("{} ({})", p.item.title, truncated(&p.item.summary, 52)))
        .collect();
    let wx_lines: Vec<String> = projected
        .iter()
        .filter(|p| {
            matches!(
                p.item.category,
                BriefingHazardCategory::Metar | BriefingHazardCategory::Taf
            ) && (key_airports.iter().any(|k| same_airport(k, &p.item.code))
                || matches!(p.item.flight_category.as_deref(), Some("LIFR" | "IFR")))
        })
        .take(8)
        .map(|p| format!("{}: {}", p.item.title, truncated(&p.item.summary, 46)))
        .collect();
    let adeq_lines: Vec<String> = adequacy.iter().map(|a| a.summary.clone()).collect();
    let uoa_count = projected
        .iter()
        .filter(|p| p.item.sections.iter().any(|s| s == "uoa"))
        .count();
    let sig_count = projected
        .iter()
        .filter(|p| p.item.category == BriefingHazardCategory::WeatherAdvisory)
        .count();

    let mut lines = vec![format!("ROUTE: {title} | KEY: {}", key_airports.join(", "))];
    lines.push(format!(
        "TFR/SECURITY: {}",
        if tfr_lines.is_empty() {
            "None".to_owned()
        } else {
            tfr_lines.join("; ")
        }
    ));
    lines.push(format!(
        "RWY CLOSURES: {}",
        if rwy_lines.is_empty() {
            "None".to_owned()
        } else {
            rwy_lines.join("; ")
        }
    ));
    if !adeq_lines.is_empty() {
        lines.push(format!("RWY ADEQUACY: {}", adeq_lines.join("; ")));
    }
    if !wx_lines.is_empty() {
        lines.push(format!("KEY WX: {}", wx_lines.join("; ")));
    }
    lines.push(format!(
        "COUNTS: wx_adv={sig_count}, uas_areas={uoa_count}, total={}",
        projected.len()
    ));
    let joined = lines.join("\n");
    if joined.chars().count() <= 1_100 {
        joined
    } else {
        truncated(&joined, 1_100)
    }
}

/// Orders projected candidates placing Tier-0 items strictly before lower-priority items.
#[must_use]
pub fn prioritize_candidates<'a>(
    projected: &'a [BriefingProjectedItem],
    key_airports: &[String],
    limit: usize,
) -> Vec<&'a BriefingProjectedItem> {
    let mut tier0: Vec<&'a BriefingProjectedItem> = Vec::new();
    let mut tier1: Vec<&'a BriefingProjectedItem> = Vec::new();
    let mut advisory: Vec<&'a BriefingProjectedItem> = Vec::new();

    for p in projected {
        if is_tier0_projected(p, key_airports) {
            tier0.push(p);
        } else if p.item.severity.must_show_individually() {
            tier1.push(p);
        } else if p.item.severity == BriefingSeverity::Advisory {
            advisory.push(p);
        }
    }
    let sort_fn = |a: &&BriefingProjectedItem, b: &&BriefingProjectedItem| {
        a.phase
            .sort_order()
            .cmp(&b.phase.sort_order())
            .then_with(|| a.item.severity.cmp(&b.item.severity))
            .then_with(|| a.item.title.cmp(&b.item.title))
    };
    tier0.sort_by(sort_fn);
    tier1.sort_by(sort_fn);
    advisory.sort_by(sort_fn);

    let mut out = tier0;
    out.extend(tier1);
    out.extend(advisory);
    out.truncate(limit.max(12));
    out
}
