//! Cleared route text and element-level route differences.

use serde::{Deserialize, Serialize};

use crate::clearance::{
    ClearanceFlight, ClearanceLimit, ClearedRoute, DepartureClearance, SidAssignment,
};
use crate::icao::RouteToken;
use crate::plan::standby::parse_atc_amendment_clipboard;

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

/// Item 15 route text the clearance grants, resolved against the plan it was issued for.
pub(super) fn cleared_route(
    clearance: &DepartureClearance,
    issued_for: &ClearanceFlight,
) -> String {
    let mut route = match &clearance.route {
        ClearedRoute::AsFiled => words(&issued_for.filed.route),
        ClearedRoute::FullRoute { route_text } => {
            // A limit that is a fix belongs to the route; only an airport repeats the destination.
            let destination = match &clearance.clearance_limit {
                ClearanceLimit::Airport { ident } => Some(ident.as_str()),
                ClearanceLimit::Fix { .. } => issued_for.plan.destination.as_deref(),
            };
            let parsed =
                parse_atc_amendment_clipboard(route_text, Some(&clearance.departure), destination);
            words(&parsed.route_raw)
        }
    };
    if let Some(sid) = &clearance.sid {
        fly_departure_procedure(&mut route, sid, clearance.route == ClearedRoute::AsFiled);
    }
    route.join(" ")
}

/// Puts the assigned procedure in front of the route.
///
/// "SID, transition, then as filed" joins the filed route at the transition, and replaces a filed
/// procedure, so filed elements before the join are not flown. A full route clearance is already
/// the whole route and loses nothing.
fn fly_departure_procedure(route: &mut Vec<String>, sid: &SidAssignment, as_filed: bool) {
    let name = sid.name.trim().to_ascii_uppercase();
    route.retain(|word| *word != name);
    if as_filed {
        while route
            .first()
            .is_some_and(|word| word == "DCT" || is_procedure_name(word))
        {
            route.remove(0);
        }
    }
    let transition = sid
        .transition
        .as_deref()
        .map(|t| t.trim().to_ascii_uppercase())
        .filter(|t| !t.is_empty());
    if let Some(transition) = transition {
        match route.iter().position(|word| *word == transition) {
            Some(at) if as_filed => drop(route.drain(..at)),
            Some(_) => {}
            None => route.insert(0, transition),
        }
    }
    route.insert(0, name);
}

/// Published procedures are filed as letters followed by a revision digit (`PORTT4`). No airway,
/// fix, or navaid is spelled with three or more letters and one final digit.
fn is_procedure_name(word: &str) -> bool {
    word.strip_suffix(|c: char| c.is_ascii_digit())
        .is_some_and(|stem| stem.len() >= 3 && stem.bytes().all(|b| b.is_ascii_uppercase()))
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

/// Merges two routes into one list in flying order, marking what was added and removed.
pub(super) fn diff_routes(old: &str, new: &str) -> Vec<RouteElement> {
    let (old, new) = (elements(old), elements(new));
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
