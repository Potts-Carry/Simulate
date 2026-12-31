//! Three-way route merge. All metadata travels as a single source index into
//! the immutable local plan followed by its flight-scoped Set aside list.
mod align;
mod difference;
pub(crate) use difference::difference;

use align::align;
use flightdeck_link::connext::plan::format_user_coord_ident;
use flightdeck_ownship::{RouteWaypoint, telemetry::PanelGuidance};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Deserialize)]
pub(crate) struct Point {
    pub(crate) ident: String,
    lat: f64,
    lon: f64,
    #[serde(default)]
    coordinate: bool,
    #[serde(default)]
    assigned: bool,
}

impl Point {
    pub(crate) fn as_waypoint(&self) -> RouteWaypoint {
        RouteWaypoint {
            ident: self.ident.clone(),
            latitude_deg: self.lat,
            longitude_deg: self.lon,
            has_coords: true,
            altitude_constraint: None,
        }
    }

    pub(crate) fn wire(wp: &RouteWaypoint) -> Self {
        Self {
            ident: wp.ident.clone(),
            lat: if wp.has_coords {
                wp.latitude_deg
            } else {
                f64::NAN
            },
            lon: wp.longitude_deg,
            assigned: false,
            coordinate: wp.has_coords
                && wp.ident == format_user_coord_ident(wp.latitude_deg, wp.longitude_deg),
        }
    }

    fn key(&self) -> (&str, Option<f64>) {
        let name = self.ident.trim();
        if let Some((base, dist)) = name.rsplit_once(' ')
            && dist.starts_with(['+', '-'])
            && let Ok(offset) = dist.parse::<f64>()
        {
            return (base.trim(), Some(offset));
        }
        (name, None)
    }

    fn bare(&self) -> bool {
        if !self.coordinate {
            return false;
        }
        if self.ident == format_user_coord_ident(self.lat, self.lon) {
            return true;
        }
        // Host coordinate labels also use suffix hemispheres (ddmm.mNdddmm.mW).
        let Some((latitude, longitude)) = self.ident.split_once(['N', 'S']) else {
            return false;
        };
        let Some(longitude) = longitude.strip_suffix(['E', 'W']) else {
            return false;
        };
        let axis = |axis: &str| axis.parse::<f64>().is_ok_and(|v| v.is_finite());
        axis(latitude) && axis(longitude)
    }

    pub(crate) fn same(&self, other: &Self) -> bool {
        let (a, da) = self.key();
        let (b, db) = other.key();
        // The encoder drops long labels and explicit offsets on bare coordinates.
        // A named coordinate is never a wildcard for another named fix.
        ((a.eq_ignore_ascii_case(b) && da == db) || self.bare() || other.bare())
            && other
                .as_waypoint()
                .distance_nm(self.lat, self.lon)
                .is_some_and(|d| d <= 0.15)
    }

    pub(crate) fn matches(&self, wp: &RouteWaypoint) -> bool {
        if !wp.has_coords {
            return !wp.ident.is_empty() && self.ident.eq_ignore_ascii_case(&wp.ident);
        }
        self.same(&Self::wire(wp))
    }
}

/// The host supplies database-resolved positions for bare airport or fix identifiers.
/// Only adjacent offset points use the database kind for disambiguation.
pub(crate) fn incoming(
    wire: &[RouteWaypoint],
    resolved: &[Point],
    previous: &[Point],
) -> (Vec<Point>, Vec<Value>) {
    let mut points = Vec::new();
    let mut labels = Vec::new();
    for (i, wp) in wire.iter().enumerate() {
        let mut point = Point::wire(wp);
        let mut label = Value::Null;
        if let Some(db) = resolved.get(i) {
            if !wp.has_coords && !db.coordinate {
                point.lat = db.lat;
                point.lon = db.lon;
            }
            if db.coordinate
                && wp.has_coords
                && let Some((ident, name)) = offset(&point, i, resolved)
            {
                point.ident.clone_from(&ident);
                label = json!({"ident":ident,"name":name});
            } else if db.coordinate
                && wp.has_coords
                && let Some(signed) = prior_offset(wp, previous)
            {
                // The airport next to an offset may disappear in this edit.
                point.ident.clone_from(&signed.ident);
            }
        }
        points.push(point);
        labels.push(label);
    }
    (points, labels)
}

fn prior_offset<'a>(wp: &RouteWaypoint, previous: &'a [Point]) -> Option<&'a Point> {
    let mut candidates = previous.iter().filter(|p| {
        let (base, distance) = p.key();
        distance.is_some()
            && base.eq_ignore_ascii_case(&wp.ident)
            && wp.distance_nm(p.lat, p.lon).is_some_and(|d| d <= 0.15)
    });
    let first = candidates.next()?;
    candidates.all(|p| p.key() == first.key()).then_some(first)
}

fn offset(p: &Point, i: usize, resolved: &[Point]) -> Option<(String, String)> {
    let base = p.ident.trim().to_ascii_uppercase();
    let next = resolved.get(i.saturating_add(1));
    let prev = i.checked_sub(1).and_then(|k| resolved.get(k));
    for (neighbor, sign, where_) in [(next, "-", "before"), (prev, "+", "after")] {
        let Some(n) = neighbor.filter(|q| !q.coordinate && base.eq_ignore_ascii_case(&q.ident))
        else {
            continue;
        };
        let nm = p.as_waypoint().distance_nm(n.lat, n.lon)?;
        if (0.5..=100.).contains(&nm) {
            let d = if (nm - nm.round()).abs() < 0.15 {
                format!("{nm:.0}")
            } else {
                format!("{nm:.1}")
            };
            return Some((
                format!("{base} {sign}{d}"),
                format!("{d} NM {where_} {base}"),
            ));
        }
    }
    None
}

#[derive(Default)]
pub(crate) struct Plan<'a> {
    pub(crate) local: &'a [Point],
    pub(crate) history: &'a [Point],
    pub(crate) gaps: Option<&'a [usize]>,
}

impl Plan<'_> {
    fn order(&self) -> Vec<usize> {
        let n = self.local.len();
        if let Some(gaps) = self.gaps {
            let mut order = (0..n + self.history.len()).collect::<Vec<_>>();
            order.sort_by_key(|&i| {
                if i < n {
                    (i, true)
                } else {
                    (gaps.get(i - n).copied().unwrap_or(n).min(n), false)
                }
            });
            return order;
        }
        // Older callers supply the complete previous route including live points.
        let prior = self.history.iter().collect::<Vec<_>>();
        let mut cursor = 0;
        let mut order = Vec::new();
        for (i, matched) in align(&prior, self.local, &[]).into_iter().enumerate() {
            if let Some(k) = matched.filter(|&k| k >= cursor) {
                order.extend((cursor..k).map(|j| n + j));
                cursor = k.wrapping_add(1);
            }
            order.push(i);
        }
        order.extend((cursor..self.history.len()).map(|j| n + j));
        order
    }

    fn matches(&self, order: &[usize], panel: &[Point]) -> Vec<Option<usize>> {
        let sources = self.local.iter().chain(self.history).collect::<Vec<_>>();
        let sorted = order
            .iter()
            .filter_map(|i| sources.get(*i).copied())
            .collect::<Vec<_>>();
        let live = order
            .iter()
            .map(|i| *i < self.local.len())
            .collect::<Vec<_>>();
        align(&sorted, panel, &live)
            .into_iter()
            .map(|m| m.and_then(|k| order.get(k).copied()))
            .collect()
    }

    pub(crate) fn merge(&self, base: &[Point], panel: &[Point], active: &PanelGuidance) -> Value {
        let order = self.order();
        let matches = self.matches(&order, panel);
        let rows = merged_rows(base, self.local, panel, &matches);
        let (panels, sources): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
        let points = self.local.iter().chain(self.history).collect::<Vec<_>>();
        let local_altitude = sources
            .iter()
            .map(|s| s.and_then(|i| points.get(i)).is_some_and(|p| p.assigned))
            .collect::<Vec<_>>();
        let mut aside = Vec::new();
        let mut gaps = Vec::new();
        let mut gap = 0;
        for &i in &order {
            if let Some(slot) = sources.iter().position(|&s| s == Some(i)) {
                gap = slot.wrapping_add(1);
            } else {
                aside.push(i);
                gaps.push(gap);
            }
        }
        let rows = panels.iter().zip(&sources).filter_map(|(p, s)| {
            p.and_then(|i| panel.get(i))
                .or_else(|| s.and_then(|i| self.local.get(i)))
        });
        let index = active_index(rows, active);
        json!({"action":if panel.is_empty() {"clear"} else {"import"},"history":order,"matches":matches,
               "panels":panels,"sources":sources,"localAltitude":local_altitude,"aside":aside,"gaps":gaps,"index":index})
    }
}

type Row = (Option<usize>, Option<usize>);

// Apply each side's deletions relative to the common base. Panel order breaks
// conflicting moves. Keep local additions beside their next surviving neighbor.
// Explicit imports, first contact and clears have no shared base.
fn merged_rows(
    base: &[Point],
    local: &[Point],
    panel: &[Point],
    matches: &[Option<usize>],
) -> Vec<Row> {
    let previous = base.iter().collect::<Vec<_>>();
    let local_base = align(&previous, local, &[]);
    let panel_base = align(&previous, panel, &[]);
    let shared = !panel.is_empty() && local_base.iter().any(Option::is_some);
    let mut rows = Vec::new();
    for (i, &source) in matches.iter().enumerate() {
        let deleted = shared
            && panel_base
                .get(i)
                .is_some_and(|b| b.is_some() && !local_base.contains(b));
        if !deleted {
            rows.push((Some(i), source));
        }
    }
    if shared {
        for (i, b) in local_base.iter().enumerate().rev() {
            if b.is_some() || matches.contains(&Some(i)) {
                continue;
            }
            let at = rows
                .iter()
                .position(|(_, s)| s.is_some_and(|k| k > i && k < local.len()))
                .unwrap_or(rows.len());
            rows.insert(at, (None, Some(i)));
        }
    }
    rows
}

// Guidance may arrive with the route or on its own. A named destination is
// sufficient only if it is unique. Use the leg origin to resolve a repeat.
pub(crate) fn active_index<'a>(
    route: impl Iterator<Item = &'a Point>,
    active: &PanelGuidance,
) -> Option<usize> {
    let (from, to) = match active {
        PanelGuidance::Leg { from, to } => (Some(from), to),
        PanelGuidance::DirectTo { to, .. } => (None, to),
        _ => return None,
    };
    let mut previous: Option<&Point> = None;
    let mut candidates = Vec::new();
    let mut legs = Vec::new();
    for (i, p) in route.enumerate() {
        if p.matches(to) {
            candidates.push(i);
            if let (Some(q), Some(start)) = (previous, from)
                && q.matches(start)
            {
                legs.push(i);
            }
        }
        previous = Some(p);
    }
    match (candidates.as_slice(), legs.as_slice()) {
        ([only], _) | (_, [only]) => Some(*only),
        _ => None,
    }
}
