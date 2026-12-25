//! Cleared route text and element-level route differences.

use serde::{Deserialize, Serialize};

use crate::clearance::{
    ClearanceFlight, ClearanceLimit, ClearedRoute, DepartureClearance, SidAssignment,
};
use crate::icao::RouteToken;
use crate::plan::airways::{AirwayPoints, continue_as_filed, spelled_out};
use crate::plan::standby::{FiledFlight, read_atc_amendment};

/// What happened to one route element between two routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ElementChange {
    /// In both routes.
    Unchanged,
    /// Only in the newer route.
    Added,
    /// Only in the older route.
    Removed,
}

/// One fix, airway, or procedure in a route comparison.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteElement {
    /// Item 15 text of the element.
    pub text: String,
    /// How it differs.
    pub change: ElementChange,
}

/// The route that a clearance grants, worked out when it arrives.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantedRoute {
    /// Item 15 text, from the assigned departure procedure on.
    pub text: String,
    /// Words of the route clearance that were not understood.
    pub unread: Vec<String>,
}

impl GrantedRoute {
    /// Resolves the route of `clearance` against the flight it was issued for. `airways` finds
    /// where a transition meets the filed route between two of its points.
    pub(super) fn of(
        clearance: &DepartureClearance,
        issued_for: &ClearanceFlight,
        airways: &AirwayPoints<'_>,
    ) -> Self {
        match &clearance.route {
            ClearedRoute::AsFiled => {
                let mut route = clearance.sid.as_ref().map_or_else(Vec::new, sid_words);
                continue_as_filed(&mut route, &words(&issued_for.filed.route), airways);
                Self {
                    text: route.join(" "),
                    unread: Vec::new(),
                }
            }
            ClearedRoute::FullRoute { route_text } => {
                // A limit that is a fix belongs to the route; only an airport repeats the
                // destination.
                let destination = match &clearance.clearance_limit {
                    ClearanceLimit::Airport { ident } => Some(ident.as_str()),
                    ClearanceLimit::Fix { .. } => issued_for.plan.destination.as_deref(),
                };
                let flight = FiledFlight {
                    aircraft_id: Some(clearance.callsign.clone()),
                    departure: Some(&clearance.departure),
                    destination,
                    route: &issued_for.filed.route,
                };
                let read = read_atc_amendment(route_text, &flight, airways);
                let mut route = words(&read.route_raw);
                if let Some(sid) = &clearance.sid {
                    put_in_front(&mut route, sid);
                }
                Self {
                    text: route.join(" "),
                    unread: read.unread,
                }
            }
        }
    }
}

/// The procedure, and its transition if one is assigned.
fn sid_words(sid: &SidAssignment) -> Vec<String> {
    [Some(sid.name.as_str()), sid.transition.as_deref()]
        .into_iter()
        .flatten()
        .map(|word| word.trim().to_ascii_uppercase())
        .filter(|word| !word.is_empty())
        .collect()
}

/// Puts the assigned procedure in front of a full route clearance, which is already the whole
/// route and loses nothing.
fn put_in_front(route: &mut Vec<String>, sid: &SidAssignment) {
    for (order, word) in sid_words(sid).into_iter().enumerate().rev() {
        if order == 0 {
            route.retain(|other| *other != word);
        } else if route.contains(&word) {
            continue;
        }
        route.insert(0, word);
    }
}

/// Route text split into uppercase words.
pub(super) fn words(route: &str) -> Vec<String> {
    route
        .split_whitespace()
        .map(str::to_ascii_uppercase)
        .collect()
}

/// Route elements in canonical spelling. `DCT` is dropped: it states how two neighbours are joined,
/// which their adjacency already says.
pub(super) fn elements(route: &str) -> Vec<String> {
    words(route)
        .into_iter()
        .filter(|word| word != "DCT")
        .map(|word| RouteToken::parse(&word).map_or(word, |token| token.to_icao()))
        .collect()
}

/// Merges two routes into one list in flying order, marking what was added and removed. Two texts
/// for the same way, one with an airway and one with its points, do not differ.
pub(super) fn diff_routes(old: &str, new: &str, airways: &AirwayPoints<'_>) -> Vec<RouteElement> {
    let (old, new) = (elements(old), elements(new));
    if spelled_out(&old, airways) == spelled_out(&new, airways) {
        let unchanged = |text| RouteElement {
            text,
            change: ElementChange::Unchanged,
        };
        return new.into_iter().map(unchanged).collect();
    }
    let common = common_tail_lengths(&old, &new);
    let common_len = |old_left: usize, new_left: usize| {
        common
            .get(old_left)
            .and_then(|row| row.get(new_left))
            .copied()
            .unwrap_or(0)
    };
    let (mut old, mut new) = (old.as_slice(), new.as_slice());
    let mut merged = Vec::with_capacity(old.len().max(new.len()));
    loop {
        let (text, change) = match (old.split_first(), new.split_first()) {
            (Some((a, old_rest)), Some((b, new_rest))) if a == b => {
                (old, new) = (old_rest, new_rest);
                (a, ElementChange::Unchanged)
            }
            (Some((_, old_rest)), Some((b, new_rest)))
                if common_len(old.len(), new_rest.len())
                    > common_len(old_rest.len(), new.len()) =>
            {
                new = new_rest;
                (b, ElementChange::Added)
            }
            (Some((a, old_rest)), _) => {
                old = old_rest;
                (a, ElementChange::Removed)
            }
            (None, Some((b, new_rest))) => {
                new = new_rest;
                (b, ElementChange::Added)
            }
            (None, None) => return merged,
        };
        merged.push(RouteElement {
            text: text.clone(),
            change,
        });
    }
}

/// `table[i][j]`: length of the longest common subsequence of the last `i` old and last `j` new
/// elements.
fn common_tail_lengths(old: &[String], new: &[String]) -> Vec<Vec<usize>> {
    let mut table: Vec<Vec<usize>> = vec![vec![0; new.len().saturating_add(1)]];
    for a in old.iter().rev() {
        let mut row = vec![0];
        let mut best = 0_usize;
        if let Some(shorter) = table.last() {
            let diagonal_and_up = shorter.iter().zip(shorter.iter().skip(1));
            for (b, (diagonal, up)) in new.iter().rev().zip(diagonal_and_up) {
                best = if a == b {
                    diagonal.saturating_add(1)
                } else {
                    best.max(*up)
                };
                row.push(best);
            }
        }
        table.push(row);
    }
    table
}
