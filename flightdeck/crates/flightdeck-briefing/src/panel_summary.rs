//! Deterministic panel summary, status bar state, closure banner, and airport grouping (`§5.1`, `§5.3`, `§7.2`).

use crate::geojson::airport_key;
use crate::models::{
    BriefingAttentionItem, BriefingHazardCategory, BriefingItemFilter, BriefingKind,
    BriefingSeverity,
};
use crate::ngb::notam::same_airport;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

const STALE_AFTER_SECS: f64 = 3_600.0;

/// Result-bar freshness and route state (`design-briefing-map §5.1`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum PanelSummaryState {
    /// Briefing matches the active route and is within `STALE_AFTER_SECS`.
    Normal,
    /// Briefing exceeds `STALE_AFTER_SECS` (`minutes` old).
    Stale {
        /// Truncated age in minutes.
        minutes: i64,
    },
    /// Active flight plan route no longer matches the briefed departure/destination pair.
    RouteChanged,
}

/// Group ordering kind in the panel (`departure < enroute < destination < other`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PanelGroupKind {
    /// Departure airport (`dep`).
    Departure,
    /// Enroute airport or area (`TFR`, `Weather`, or normalized code).
    Enroute,
    /// Destination airport (`dest`).
    Destination,
    /// Unlocated items (`other`).
    Other,
}

/// One airport or regional group in the briefing panel (`design-briefing-map §5.3`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BriefingPanelGroup {
    /// Stable group identifier (`"dep"`, `"dest"`, `"other"`, `"TFR"`, `"Weather"`, or airport key).
    pub id: String,
    /// Group role in route order.
    pub kind: PanelGroupKind,
    /// Display heading for the panel section.
    pub title: String,
    /// Warning and caution items (`§5.7` invariant: always shown individually).
    pub attention: Vec<BriefingAttentionItem>,
    /// Advisory and informational items folded into one summary line until expanded.
    pub other: Vec<BriefingAttentionItem>,
    /// Folded summary (`"2 obstacles, 1 METAR, 1 taxiway"`, most frequent first).
    pub other_breakdown: String,
}

/// Complete deterministic panel + result-bar summary built from raw briefing items and route state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BriefingPanelSummary {
    /// Freshness/route match state (`Normal`, `Stale`, or `RouteChanged`).
    pub state: PanelSummaryState,
    /// Display title (`KEWR→N51` or `<fix> (<r> NM Area)`).
    pub title: String,
    /// Briefing fetch timestamp in Unix seconds.
    pub fetched_at_unix: f64,
    /// Total warning items across the unfiltered briefing.
    pub warning_count: usize,
    /// Total caution items across the unfiltered briefing.
    pub caution_count: usize,
    /// Total advisory items across the unfiltered briefing.
    pub advisory_count: usize,
    /// Closed/unsafe NOTAMs (`ddntm`).
    pub closed_unsafe_count: usize,
    /// Non-`ddntm` RWY closure NOTAMs at departure/destination.
    pub runway_closure_count: usize,
    /// Departure METAR flight category (`VFR`, `MVFR`, `IFR`, `LIFR`), if present.
    pub departure_category: Option<String>,
    /// Destination METAR flight category, if present.
    pub destination_category: Option<String>,
    /// Briefed departure airport identifier (for route briefings).
    pub departure_airport: Option<String>,
    /// Briefed destination airport identifier (for route briefings).
    pub destination_airport: Option<String>,
    /// Closure status banner (`None` outside `Normal` state).
    pub closure_line: Option<String>,
    /// Filtered, route-ordered groups.
    pub groups: Vec<BriefingPanelGroup>,
}

/// Computes the deterministic panel summary for a briefing bundle and active filter chips.
#[must_use]
pub fn build_panel_summary(
    kind: &BriefingKind,
    fetched_at_unix: f64,
    now_unix: f64,
    current_route: Option<(&str, &str)>,
    items: &[BriefingAttentionItem],
    item_filters: &HashSet<BriefingItemFilter>,
) -> BriefingPanelSummary {
    let route_ends = match kind {
        BriefingKind::Route {
            departure,
            destination,
            ..
        } => Some((departure.as_str(), destination.as_str())),
        BriefingKind::Area { .. } => None,
    };
    let state = compute_panel_state(route_ends, current_route, fetched_at_unix, now_unix);
    let title = route_ends.map_or_else(
        || kind.display_title(),
        |(dep, dest)| format!("{dep}\u{2192}{dest}"),
    );

    let (warning_count, caution_count, advisory_count, closed_unsafe_count, runway_closure_count) =
        count_summary_totals(items, route_ends);

    let departure_airport = route_ends.map(|(dep, _)| dep.to_owned());
    let destination_airport = route_ends.map(|(_, dest)| dest.to_owned());
    let departure_category = route_ends.and_then(|(dep, _)| station_flight_category(items, dep));
    let destination_category =
        route_ends.and_then(|(_, dest)| station_flight_category(items, dest));
    let closure_line = closure_banner(&state, closed_unsafe_count, runway_closure_count);

    let filtered: Vec<&BriefingAttentionItem> = items
        .iter()
        .filter(|item| item_filters.contains(&item.item_filter()))
        .collect();
    let groups = group_items(
        &filtered,
        route_ends.map(|(d, _)| d),
        route_ends.map(|(_, d)| d),
    );

    BriefingPanelSummary {
        state,
        title,
        fetched_at_unix,
        warning_count,
        caution_count,
        advisory_count,
        closed_unsafe_count,
        runway_closure_count,
        departure_category,
        destination_category,
        departure_airport,
        destination_airport,
        closure_line,
        groups,
    }
}

/// Resolves the panel group ID opened when tapping an airport badge (`"dep"`, `"dest"`, or group key).
#[must_use]
pub fn panel_group_id_for_airport(
    airport: &str,
    departure_airport: Option<&str>,
    destination_airport: Option<&str>,
    group_ids: &[String],
) -> Option<String> {
    let key = airport_key(airport);
    if departure_airport.is_some_and(|dep| airport_key(dep) == key) {
        return Some("dep".to_owned());
    }
    if destination_airport.is_some_and(|dest| airport_key(dest) == key) {
        return Some("dest".to_owned());
    }
    group_ids.iter().find(|id| *id == &key).cloned()
}

fn compute_panel_state(
    route_ends: Option<(&str, &str)>,
    current_route: Option<(&str, &str)>,
    fetched_at_unix: f64,
    now_unix: f64,
) -> PanelSummaryState {
    if let (Some((b_dep, b_dest)), Some((c_dep, c_dest))) = (route_ends, current_route)
        && (!same_airport(b_dep, c_dep) || !same_airport(b_dest, c_dest))
    {
        return PanelSummaryState::RouteChanged;
    }
    let age_secs = now_unix - fetched_at_unix;
    if age_secs > STALE_AFTER_SECS {
        PanelSummaryState::Stale {
            minutes: (age_secs / 60.0).trunc() as i64,
        }
    } else {
        PanelSummaryState::Normal
    }
}

fn count_summary_totals(
    items: &[BriefingAttentionItem],
    route_ends: Option<(&str, &str)>,
) -> (usize, usize, usize, usize, usize) {
    let mut warn = 0usize;
    let mut caut = 0usize;
    let mut adv = 0usize;
    let mut closed_unsafe = 0usize;
    let mut rwy_closures = 0usize;
    for item in items {
        match item.severity {
            BriefingSeverity::Warning => warn = warn.wrapping_add(1),
            BriefingSeverity::Caution => caut = caut.wrapping_add(1),
            BriefingSeverity::Advisory => adv = adv.wrapping_add(1),
            BriefingSeverity::Info => {}
        }
        if item.category == BriefingHazardCategory::ClosedUnsafeNotam {
            closed_unsafe = closed_unsafe.wrapping_add(1);
        } else if is_rwy_clsd_notam(item)
            && route_ends.is_some_and(|(dep, dest)| {
                same_airport(dep, &item.code) || same_airport(dest, &item.code)
            })
        {
            rwy_closures = rwy_closures.wrapping_add(1);
        }
    }
    (warn, caut, adv, closed_unsafe, rwy_closures)
}

fn station_flight_category(items: &[BriefingAttentionItem], airport: &str) -> Option<String> {
    items
        .iter()
        .find(|i| i.category == BriefingHazardCategory::Metar && same_airport(&i.code, airport))
        .and_then(|i| i.flight_category.clone())
}

fn is_rwy_clsd_notam(item: &BriefingAttentionItem) -> bool {
    item.notam_keyword.as_deref() == Some("RWY")
        && item.encoded_text.to_ascii_uppercase().contains(" CLSD")
}

fn closure_banner(
    state: &PanelSummaryState,
    closed_unsafe_count: usize,
    runway_closure_count: usize,
) -> Option<String> {
    if *state != PanelSummaryState::Normal {
        return None;
    }
    if closed_unsafe_count > 0 {
        let notices = counted(closed_unsafe_count, "closed or unsafe notice");
        return Some(format!("{notices} at departure or destination"));
    }
    if runway_closure_count > 0 {
        let closures = counted(runway_closure_count, "runway closure");
        return Some(format!("{closures} at departure or destination"));
    }
    Some("Flight Service lists no closures at departure or destination".to_owned())
}

/// `1 runway closure`, `2 runway closures`.
pub(crate) fn counted(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

fn group_items(
    items: &[&BriefingAttentionItem],
    departure: Option<&str>,
    destination: Option<&str>,
) -> Vec<BriefingPanelGroup> {
    let mut by_key: HashMap<String, Vec<BriefingAttentionItem>> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for item in items {
        let key = group_key(item, departure, destination);
        by_key
            .entry(key.clone())
            .or_insert_with(|| {
                order.push(key);
                Vec::new()
            })
            .push((*item).clone());
    }

    let mut groups: Vec<BriefingPanelGroup> = order
        .into_iter()
        .filter_map(|key| {
            let members = by_key.remove(&key)?;
            Some(build_group(key, members, departure, destination))
        })
        .collect();

    groups.sort_by(compare_groups);
    groups
}

fn build_group(
    key: String,
    mut members: Vec<BriefingAttentionItem>,
    departure: Option<&str>,
    destination: Option<&str>,
) -> BriefingPanelGroup {
    members.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| a.title.cmp(&b.title))
    });
    let kind = match key.as_str() {
        "dep" => PanelGroupKind::Departure,
        "dest" => PanelGroupKind::Destination,
        "other" => PanelGroupKind::Other,
        _ => PanelGroupKind::Enroute,
    };
    let title = match kind {
        PanelGroupKind::Departure => format!("Departure, {}", departure.unwrap_or("")),
        PanelGroupKind::Destination => {
            format!("Destination, {}", destination.unwrap_or(""))
        }
        PanelGroupKind::Other => "Without a place".to_owned(),
        PanelGroupKind::Enroute => key.clone(),
    };
    let mut attention = Vec::new();
    let mut other = Vec::new();
    for item in members {
        if item.severity.must_show_individually() {
            attention.push(item);
        } else {
            other.push(item);
        }
    }
    let other_breakdown = format_other_breakdown(&other);
    BriefingPanelGroup {
        id: key,
        kind,
        title,
        attention,
        other,
        other_breakdown,
    }
}

fn compare_groups(a: &BriefingPanelGroup, b: &BriefingPanelGroup) -> Ordering {
    a.kind
        .cmp(&b.kind)
        .then_with(|| a.attention.is_empty().cmp(&b.attention.is_empty()))
        .then_with(|| {
            let wa = a
                .attention
                .first()
                .map_or(BriefingSeverity::Info, |i| i.severity);
            let wb = b
                .attention
                .first()
                .map_or(BriefingSeverity::Info, |i| i.severity);
            wa.cmp(&wb)
        })
        .then_with(|| a.title.cmp(&b.title))
}

fn group_key(
    item: &BriefingAttentionItem,
    departure: Option<&str>,
    destination: Option<&str>,
) -> String {
    if item.sections.iter().any(|s| s == "ntmdep") {
        return "dep".to_owned();
    }
    if item.sections.iter().any(|s| s == "ntmdest") {
        return "dest".to_owned();
    }
    if departure.is_some_and(|dep| same_airport(&item.code, dep)) {
        return "dep".to_owned();
    }
    if destination.is_some_and(|dest| same_airport(&item.code, dest)) {
        return "dest".to_owned();
    }
    if !item.has_location() {
        return "other".to_owned();
    }
    match item.category {
        BriefingHazardCategory::Notam
        | BriefingHazardCategory::ClosedUnsafeNotam
        | BriefingHazardCategory::Unclassified
        | BriefingHazardCategory::Metar
        | BriefingHazardCategory::Taf => airport_key(&item.code),
        BriefingHazardCategory::Tfr => "TFR".to_owned(),
        BriefingHazardCategory::WeatherAdvisory | BriefingHazardCategory::Pirep => {
            "Weather".to_owned()
        }
    }
}

fn format_other_breakdown(other: &[BriefingAttentionItem]) -> String {
    let mut counts: HashMap<(String, String), usize> = HashMap::new();
    for item in other {
        let entry = counts.entry(item_words(item)).or_insert(0);
        *entry = entry.wrapping_add(1);
    }
    let mut sorted: Vec<((String, String), usize)> = counts.into_iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    sorted
        .into_iter()
        .map(|((one, many), count)| format!("{count} {}", if count == 1 { one } else { many }))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What an item is about, for one and for several of them.
fn item_words(item: &BriefingAttentionItem) -> (String, String) {
    let (one, many) = match item.category {
        BriefingHazardCategory::Metar => ("METAR", "METARs"),
        BriefingHazardCategory::Taf => ("TAF", "TAFs"),
        BriefingHazardCategory::Pirep => ("pilot report", "pilot reports"),
        BriefingHazardCategory::WeatherAdvisory => ("weather advisory", "weather advisories"),
        BriefingHazardCategory::Tfr => ("flight restriction", "flight restrictions"),
        BriefingHazardCategory::ClosedUnsafeNotam
        | BriefingHazardCategory::Notam
        | BriefingHazardCategory::Unclassified => match item.notam_keyword.as_deref() {
            Some("RWY") => ("runway", "runways"),
            Some("TWY") => ("taxiway", "taxiways"),
            Some("APRON" | "RAMP") => ("apron", "aprons"),
            Some("OBST") => ("obstacle", "obstacles"),
            Some("NAV") => ("navaid", "navaids"),
            Some("COM") => ("radio", "radios"),
            Some("SVC") => ("service", "services"),
            Some("IAP") => ("approach", "approaches"),
            Some("SID" | "ODP") => ("departure", "departures"),
            Some("STAR") => ("arrival", "arrivals"),
            Some("AIRSPACE") => ("airspace", "airspaces"),
            _ => ("other notice", "other notices"),
        },
    };
    (one.to_owned(), many.to_owned())
}
