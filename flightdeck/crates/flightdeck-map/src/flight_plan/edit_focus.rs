//! Which part of a route an edit is about, for a map that shows the pilot what changed.

use core::ops::Range;

use serde::{Deserialize, Serialize};

/// Two points closer than this, in degrees, are the same place. ICAO route text gives a picked point
/// to the minute, so a point that went through it comes back up to half a minute away.
const SAME_PLACE_DEG: f64 = 0.5 / 60.0 + 1e-6;

/// A point of a route, as far as a map is concerned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditedPoint {
    /// Latitude in degrees.
    pub latitude_deg: f64,
    /// East-positive longitude in degrees.
    pub longitude_deg: f64,
    /// Role of the point in its procedure, such as `IAF` or `FAF`.
    #[serde(default)]
    pub procedure_role_tag: String,
    /// Whether the point is flown only after a missed approach.
    #[serde(default)]
    pub is_missed_approach: bool,
}

/// A route before and after an edit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteEdit {
    /// The points before.
    pub before: Vec<EditedPoint>,
    /// The points after.
    pub after: Vec<EditedPoint>,
    /// Whether the route before stays on the map beside the new one, as a clearance does until the
    /// pilot accepts it.
    #[serde(default)]
    pub is_before_shown: bool,
}

/// The points that a map shows for `edit`, or none when no point moved.
///
/// An edit inside the route is about the points around it, an approach about the way from the last
/// point before it to the final approach fix, and a new end about the whole route.
#[must_use]
pub fn edit_focus(edit: &RouteEdit) -> Vec<EditedPoint> {
    let before = flown(&edit.before);
    let after = flown(&edit.after);
    if is_same(&before, &after)
        || is_same(&before, &after.iter().rev().copied().collect::<Vec<_>>())
    {
        return Vec::new();
    }
    if before.len() < 2 || after.len() < 2 {
        return after.into_iter().cloned().collect();
    }
    let kept_ahead = same_from_start(&before, &after);
    let kept_behind = same_from_end(&before, &after, kept_ahead);
    let changed = around(kept_ahead, kept_behind, after.len());

    if let Some(end) = new_final_fix(&after, kept_ahead, kept_behind) {
        return points(&after, changed.start..end);
    }
    if edit.is_before_shown {
        let mut shown = points(&after, changed);
        shown.extend(points(
            &before,
            around(kept_ahead, kept_behind, before.len()),
        ));
        return shown;
    }
    if kept_behind == 0 {
        return after.into_iter().cloned().collect();
    }
    points(&after, changed)
}

fn flown(points: &[EditedPoint]) -> Vec<&EditedPoint> {
    points
        .iter()
        .filter(|point| !point.is_missed_approach)
        .collect()
}

fn is_same_place(a: &EditedPoint, b: &EditedPoint) -> bool {
    (a.latitude_deg - b.latitude_deg).abs() < SAME_PLACE_DEG
        && (a.longitude_deg - b.longitude_deg).abs() < SAME_PLACE_DEG
}

fn is_same(a: &[&EditedPoint], b: &[&EditedPoint]) -> bool {
    a.len() == b.len() && same_from_start(a, b) == a.len()
}

fn same_from_start(a: &[&EditedPoint], b: &[&EditedPoint]) -> usize {
    a.iter()
        .zip(b)
        .take_while(|(a, b)| is_same_place(a, b))
        .count()
}

/// How many points at the end both routes share, besides the first `ahead`.
fn same_from_end(a: &[&EditedPoint], b: &[&EditedPoint], ahead: usize) -> usize {
    let left = a.len().min(b.len()).saturating_sub(ahead);
    a.iter()
        .rev()
        .zip(b.iter().rev())
        .take(left)
        .take_while(|(a, b)| is_same_place(a, b))
        .count()
}

/// The changed points of a route `count` long, with the unchanged one on each side.
fn around(kept_ahead: usize, kept_behind: usize, count: usize) -> Range<usize> {
    let end = count.saturating_sub(kept_behind).saturating_add(1);
    kept_ahead.saturating_sub(1)..end.min(count)
}

/// Where the points up to a final approach fix end that the edit put into the route.
fn new_final_fix(after: &[&EditedPoint], kept_ahead: usize, kept_behind: usize) -> Option<usize> {
    after
        .iter()
        .enumerate()
        .take(after.len().saturating_sub(kept_behind))
        .skip(kept_ahead)
        .find(|(_, point)| point.procedure_role_tag.contains("FAF"))
        .map(|(index, _)| index.saturating_add(1))
}

fn points(route: &[&EditedPoint], range: Range<usize>) -> Vec<EditedPoint> {
    route
        .iter()
        .take(range.end)
        .skip(range.start)
        .map(|point| (*point).clone())
        .collect()
}

#[cfg(test)]
mod tests;
