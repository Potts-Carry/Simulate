//! Deterministic chapter clustering and North-Up bounding boxes.

use crate::models::{
    BriefingCameraPreset, BriefingFlightPhase, BriefingHazardCategory, BriefingProjectedItem,
    BriefingSeverity, BriefingTourStop,
};
use crate::ngb::geometry::truncated;
use crate::ngb::notam::same_airport;
use crate::runway::{BriefingRunwayAdequacy, is_runway_closure_item, is_special_security_airspace};
use crate::tour::summary::{make_advisory_group_stop, make_surface_wx_stop};
use std::collections::BTreeSet;

/// Computes `[min_lat, min_lon, max_lat, max_lon]` enclosing all coordinates/polygons of `items`.
#[must_use]
pub fn bounds_for_projected(items: &[&BriefingProjectedItem]) -> Option<[f64; 4]> {
    let mut min_lat = f64::INFINITY;
    let mut max_lat = f64::NEG_INFINITY;
    let mut min_lon = f64::INFINITY;
    let mut max_lon = f64::NEG_INFINITY;
    let mut count = 0usize;

    for &p in items {
        if let Some(ring) = p
            .item
            .geometry
            .as_ref()
            .and_then(|g| g.closed_polygon_ring_lon_lat(72))
        {
            for &[lon, lat] in &ring {
                min_lat = min_lat.min(lat);
                max_lat = max_lat.max(lat);
                min_lon = min_lon.min(lon);
                max_lon = max_lon.max(lon);
                count = count.wrapping_add(1);
            }
        } else if let Some(anch) = &p.anchor {
            let pad = anch.radius_nm.unwrap_or(1.5) / 60.0;
            min_lat = min_lat.min(anch.latitude_deg - pad);
            max_lat = max_lat.max(anch.latitude_deg + pad);
            min_lon = min_lon.min(anch.longitude_deg - pad);
            max_lon = max_lon.max(anch.longitude_deg + pad);
            count = count.wrapping_add(1);
        }
    }
    if count == 0 || !min_lat.is_finite() {
        return None;
    }
    Some([min_lat, min_lon, max_lat, max_lon])
}

/// Builds concise sub-highlight pill labels aligned 1:1 with bound items.
#[must_use]
pub fn build_sub_highlight_labels(items: &[&BriefingProjectedItem]) -> Vec<String> {
    items
        .iter()
        .map(|p| match p.item.category {
            BriefingHazardCategory::Metar => format!(
                "{} {}",
                p.item.code,
                p.item.flight_category.as_deref().unwrap_or("OBS")
            ),
            BriefingHazardCategory::Taf => format!(
                "{} TAF{}",
                p.item.code,
                p.item
                    .flight_category
                    .as_deref()
                    .map(|c| format!(" {c}"))
                    .unwrap_or_default()
            ),
            _ => truncated(&p.item.title, 22),
        })
        .collect()
}

/// Clusters projected `.warning` and `.caution` items into high-signal chronological chapters.
#[must_use]
pub fn build_clustered_stops(
    projected: &[&BriefingProjectedItem],
    key_airports: &[String],
    adequacy: &[BriefingRunwayAdequacy],
) -> Vec<BriefingTourStop> {
    let buckets = partition_projected(projected);
    let mut stops = Vec::new();
    for (idx, p) in buckets.rwy_closures.into_iter().enumerate() {
        stops.push(make_runway_closure_stop(idx, p, adequacy));
    }
    for (idx, p) in buckets.tfr_security.into_iter().enumerate() {
        stops.push(make_security_stop(idx, p));
    }
    if !buckets.surface_wx.is_empty() {
        stops.push(make_surface_wx_stop(&buckets.surface_wx, key_airports));
    }
    if !buckets.wx_warnings.is_empty() {
        stops.push(make_advisory_group_stop(
            "wx-warn",
            "Severe Enroute Weather Advisories",
            &buckets.wx_warnings,
        ));
    }
    if !buckets.wx_cautions.is_empty() {
        stops.push(make_advisory_group_stop(
            "wx-caut",
            "AIRMET / G-AIRMET Advisories",
            &buckets.wx_cautions,
        ));
    }
    append_segment_clusters(
        buckets.uas_dep,
        buckets.uas_enr,
        buckets.uas_dest,
        buckets.other_dep,
        buckets.other_dest_enr,
        &mut stops,
    );
    stops.sort_by(compare_chapter_stops);
    stops
}

struct ChapterBuckets<'a> {
    tfr_security: Vec<&'a BriefingProjectedItem>,
    rwy_closures: Vec<&'a BriefingProjectedItem>,
    surface_wx: Vec<&'a BriefingProjectedItem>,
    wx_warnings: Vec<&'a BriefingProjectedItem>,
    wx_cautions: Vec<&'a BriefingProjectedItem>,
    uas_dep: Vec<&'a BriefingProjectedItem>,
    uas_enr: Vec<&'a BriefingProjectedItem>,
    uas_dest: Vec<&'a BriefingProjectedItem>,
    other_dep: Vec<&'a BriefingProjectedItem>,
    other_dest_enr: Vec<&'a BriefingProjectedItem>,
}

fn partition_projected<'a>(projected: &[&'a BriefingProjectedItem]) -> ChapterBuckets<'a> {
    let mut b = ChapterBuckets {
        tfr_security: Vec::new(),
        rwy_closures: Vec::new(),
        surface_wx: Vec::new(),
        wx_warnings: Vec::new(),
        wx_cautions: Vec::new(),
        uas_dep: Vec::new(),
        uas_enr: Vec::new(),
        uas_dest: Vec::new(),
        other_dep: Vec::new(),
        other_dest_enr: Vec::new(),
    };
    for &p in projected {
        let upper = p.item.encoded_text.to_ascii_uppercase();
        if is_special_security_airspace(&p.item) {
            b.tfr_security.push(p);
        } else if p.item.category == BriefingHazardCategory::ClosedUnsafeNotam
            || is_runway_closure_item(&p.item, &upper)
        {
            b.rwy_closures.push(p);
        } else if matches!(
            p.item.category,
            BriefingHazardCategory::Metar | BriefingHazardCategory::Taf
        ) {
            b.surface_wx.push(p);
        } else if matches!(
            p.item.category,
            BriefingHazardCategory::WeatherAdvisory | BriefingHazardCategory::Pirep
        ) {
            if p.item.severity == BriefingSeverity::Warning {
                b.wx_warnings.push(p);
            } else {
                b.wx_cautions.push(p);
            }
        } else if p.item.sections.iter().any(|s| s == "uoa")
            || p.item.notam_keyword.as_deref() == Some("AIRSPACE")
        {
            match p.phase {
                BriefingFlightPhase::Departure | BriefingFlightPhase::Climb => b.uas_dep.push(p),
                BriefingFlightPhase::Approach | BriefingFlightPhase::Destination => {
                    b.uas_dest.push(p)
                }
                BriefingFlightPhase::Enroute | BriefingFlightPhase::Descent => b.uas_enr.push(p),
            }
        } else if matches!(
            p.phase,
            BriefingFlightPhase::Departure | BriefingFlightPhase::Climb
        ) {
            b.other_dep.push(p);
        } else {
            b.other_dest_enr.push(p);
        }
    }
    b
}

fn append_segment_clusters(
    uas_dep: Vec<&BriefingProjectedItem>,
    uas_enr: Vec<&BriefingProjectedItem>,
    uas_dest: Vec<&BriefingProjectedItem>,
    other_dep: Vec<&BriefingProjectedItem>,
    other_dest_enr: Vec<&BriefingProjectedItem>,
    stops: &mut Vec<BriefingTourStop>,
) {
    if !uas_dep.is_empty() {
        stops.push(make_uas_cluster_stop(
            "uas-dep",
            BriefingFlightPhase::Departure,
            "Departure UAS Operating Areas",
            &uas_dep,
        ));
    }
    if !uas_enr.is_empty() {
        stops.push(make_uas_cluster_stop(
            "uas-enr",
            BriefingFlightPhase::Enroute,
            "Enroute Low-Level UAS Corridors",
            &uas_enr,
        ));
    }
    if !uas_dest.is_empty() {
        stops.push(make_uas_cluster_stop(
            "uas-dest",
            BriefingFlightPhase::Destination,
            "Arrival UAS Operating Areas",
            &uas_dest,
        ));
    }
    if !other_dep.is_empty() {
        stops.push(make_misc_cluster_stop(
            "notam-dep",
            BriefingFlightPhase::Departure,
            "Departure NOTAMs & Procedures",
            &other_dep,
        ));
    }
    if !other_dest_enr.is_empty() {
        stops.push(make_misc_cluster_stop(
            "notam-arr",
            BriefingFlightPhase::Destination,
            "Enroute / Arrival NOTAMs",
            &other_dest_enr,
        ));
    }
}

fn make_runway_closure_stop(
    idx: usize,
    p: &BriefingProjectedItem,
    adequacy: &[BriefingRunwayAdequacy],
) -> BriefingTourStop {
    let mut badges = p.factual_badges.clone();
    let adeq = adequacy
        .iter()
        .find(|a| same_airport(&a.airport, &p.item.code));
    let mut takeaway = truncated(&p.item.summary, 150);
    if let Some(a) = adeq {
        badges.push(format_open_max_badge(a));
        if !a.restrictions.is_empty() {
            badges.push("RWY RESTRICTION".to_owned());
        }
        takeaway = truncated(&format!("{takeaway}. {}", a.summary), 220);
    }
    let anch = p.anchor.as_ref();
    BriefingTourStop {
        id: format!("rwy-{}", idx.wrapping_add(1)),
        phase: p.phase,
        title: format!("RWY CLSD \u{00b7} {}", p.item.title),
        pilot_takeaway: takeaway,
        item_ids: vec![p.item.id.clone()],
        max_severity: p.item.severity,
        factual_badges: dedup_badges(badges),
        focus_latitude_deg: anch.map(|a| a.latitude_deg),
        focus_longitude_deg: anch.map(|a| a.longitude_deg),
        focus_radius_nm: anch.and_then(|a| a.radius_nm),
        preferred_bearing_deg: anch.and_then(|a| a.preferred_bearing_deg),
        camera_preset: BriefingCameraPreset::RunwayDetail,
        along_track_nm: p.along_track_nm,
        focus_bounds: None,
        force_north_up: false,
        sub_highlight_labels: Vec::new(),
    }
}

fn format_open_max_badge(a: &BriefingRunwayAdequacy) -> String {
    match (a.longest_takeoff_ft, a.longest_landing_ft) {
        (Some(0), Some(0)) => "ALL RWYS CLSD".to_owned(),
        (Some(to), Some(ldg)) if to == ldg => format!("OPEN MAX {to} FT"),
        (Some(to), Some(ldg)) => format!("OPEN MAX TO {to} / LDG {ldg} FT"),
        (Some(to), None) => format!("OPEN MAX TO {to} / LDG UNK"),
        (None, Some(ldg)) => format!("OPEN MAX TO UNK / LDG {ldg}"),
        (None, None) => "OPEN MAX UNK".to_owned(),
    }
}

fn make_security_stop(idx: usize, p: &BriefingProjectedItem) -> BriefingTourStop {
    let anch = p.anchor.as_ref();
    let bounds = bounds_for_projected(&[p]);
    let mut badges = p.factual_badges.clone();
    badges.insert(0, "PRIORITY TFR/SFRA".to_owned());
    BriefingTourStop {
        id: format!("tfr-sec-{}", idx.wrapping_add(1)),
        phase: p.phase,
        title: truncated(&p.item.title, 64),
        pilot_takeaway: truncated(&p.item.summary, 210),
        item_ids: vec![p.item.id.clone()],
        max_severity: p.item.severity,
        factual_badges: dedup_badges(badges),
        focus_latitude_deg: anch.map(|a| a.latitude_deg),
        focus_longitude_deg: anch.map(|a| a.longitude_deg),
        focus_radius_nm: anch.and_then(|a| a.radius_nm).or(Some(12.0)),
        preferred_bearing_deg: None,
        camera_preset: BriefingCameraPreset::AirspaceOverview,
        along_track_nm: p.along_track_nm,
        focus_bounds: bounds,
        force_north_up: true,
        sub_highlight_labels: Vec::new(),
    }
}

fn make_uas_cluster_stop(
    id: &str,
    phase: BriefingFlightPhase,
    title: &str,
    items: &[&BriefingProjectedItem],
) -> BriefingTourStop {
    let bounds = bounds_for_projected(items);
    let center = center_from_bounds(bounds, items.first().copied());
    let alt_note = items.iter().any(|p| p.altitude_conflict);
    let takeaway = if alt_note {
        format!(
            "{} UAS/airspace areas in segment; one or more overlap planned altitude. Tap pills to pulse.",
            items.len()
        )
    } else {
        format!(
            "{} low-level UAS areas in segment (typically SFC-400 ft AGL). North-Up overview; tap pills to pulse.",
            items.len()
        )
    };
    BriefingTourStop {
        id: id.to_owned(),
        phase,
        title: format!("{title} ({})", items.len()),
        pilot_takeaway: truncated(&takeaway, 210),
        item_ids: items.iter().map(|p| p.item.id.clone()).collect(),
        max_severity: items
            .iter()
            .map(|p| p.item.severity)
            .min()
            .unwrap_or(BriefingSeverity::Caution),
        factual_badges: collect_cluster_badges(items),
        focus_latitude_deg: center.map(|c| c.0),
        focus_longitude_deg: center.map(|c| c.1),
        focus_radius_nm: Some(18.0),
        preferred_bearing_deg: None,
        camera_preset: BriefingCameraPreset::AirspaceOverview,
        along_track_nm: items
            .iter()
            .filter_map(|p| p.along_track_nm)
            .min_by(f64::total_cmp),
        focus_bounds: bounds,
        force_north_up: true,
        sub_highlight_labels: build_sub_highlight_labels(items),
    }
}

fn make_misc_cluster_stop(
    id: &str,
    phase: BriefingFlightPhase,
    title: &str,
    items: &[&BriefingProjectedItem],
) -> BriefingTourStop {
    let bounds = bounds_for_projected(items);
    let center = center_from_bounds(bounds, items.first().copied());
    let summary_list: Vec<String> = items
        .iter()
        .take(3)
        .map(|p| format!("{}: {}", p.item.title, truncated(&p.item.summary, 42)))
        .collect();
    BriefingTourStop {
        id: id.to_owned(),
        phase,
        title: format!("{title} ({})", items.len()),
        pilot_takeaway: truncated(&summary_list.join(" \u{00b7} "), 215),
        item_ids: items.iter().map(|p| p.item.id.clone()).collect(),
        max_severity: items
            .iter()
            .map(|p| p.item.severity)
            .min()
            .unwrap_or(BriefingSeverity::Caution),
        factual_badges: collect_cluster_badges(items),
        focus_latitude_deg: center.map(|c| c.0),
        focus_longitude_deg: center.map(|c| c.1),
        focus_radius_nm: Some(12.0),
        preferred_bearing_deg: None,
        camera_preset: BriefingCameraPreset::AirspaceOverview,
        along_track_nm: items
            .iter()
            .filter_map(|p| p.along_track_nm)
            .min_by(f64::total_cmp),
        focus_bounds: bounds,
        force_north_up: true,
        sub_highlight_labels: build_sub_highlight_labels(items),
    }
}

fn compare_chapter_stops(a: &BriefingTourStop, b: &BriefingTourStop) -> std::cmp::Ordering {
    let rank = |s: &BriefingTourStop| -> u8 {
        if s.id.starts_with("tfr-sec-") {
            return 0;
        }
        if s.id.starts_with("rwy-") && s.phase <= BriefingFlightPhase::Climb {
            return 1;
        }
        if s.id == "wx-surface-overview" {
            return 2;
        }
        if s.phase <= BriefingFlightPhase::Enroute {
            return 3;
        }
        if s.id.starts_with("rwy-") {
            return 4;
        }
        5
    };
    rank(a)
        .cmp(&rank(b))
        .then_with(|| a.phase.sort_order().cmp(&b.phase.sort_order()))
        .then_with(|| a.max_severity.cmp(&b.max_severity))
}

/// Solves bounding-box center with first-item anchor fallback.
#[must_use]
pub fn center_from_bounds(
    bounds: Option<[f64; 4]>,
    first: Option<&BriefingProjectedItem>,
) -> Option<(f64, f64)> {
    if let Some([min_lat, min_lon, max_lat, max_lon]) = bounds {
        return Some((0.5 * (min_lat + max_lat), 0.5 * (min_lon + max_lon)));
    }
    first.and_then(|p| p.anchor.as_ref().map(|a| (a.latitude_deg, a.longitude_deg)))
}

/// Collects up to 5 distinct factual badges across a chapter.
#[must_use]
pub fn collect_cluster_badges(items: &[&BriefingProjectedItem]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    for &p in items {
        for badge in &p.factual_badges {
            if seen.len() < 5 {
                seen.insert(badge.clone());
            }
        }
    }
    seen.into_iter().take(5).collect()
}

fn dedup_badges(badges: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    badges
        .into_iter()
        .filter(|b| seen.insert(b.clone()))
        .take(6)
        .collect()
}
