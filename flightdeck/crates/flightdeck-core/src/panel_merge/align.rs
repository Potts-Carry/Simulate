//! Ordered anchors disambiguate repeated visits. Then conserve moves one for one.
use super::Point;

// Traceback takes one byte per cell. Bound auxiliary space for unusual route sizes.
const MAX_CELLS: usize = 1_048_576;
const TAKE: u8 = 1;
const SKIP_SOURCE: u8 = 2;

fn trace(left: &[&Point], right: &[Point], live: &[bool]) -> Vec<u8> {
    let cells = left.len().saturating_mul(right.len());
    if cells > MAX_CELLS {
        return Vec::new();
    }
    let mut path = vec![0; cells];
    let mut row = vec![0_usize; right.len().saturating_add(1)];
    for (i, source) in left.iter().enumerate().rev() {
        let weight = if live.get(i) == Some(&false) {
            1
        } else {
            right.len().saturating_add(1)
        };
        let mut diagonal = 0;
        for (j, target) in right.iter().enumerate().rev() {
            let next = row.get(j.saturating_add(1)).copied().unwrap_or_default();
            let Some(entry) = row.get_mut(j) else {
                continue;
            };
            let down = *entry;
            let score = diagonal + weight;
            diagonal = down;
            let choice = if score >= down.max(next) && source.same(target) {
                *entry = score;
                TAKE
            } else if down > next {
                SKIP_SOURCE
            } else {
                *entry = next;
                0
            };
            if let Some(step) = path.get_mut(i * right.len() + j) {
                *step = choice;
            }
        }
    }
    path
}

pub(super) fn align(left: &[&Point], right: &[Point], live: &[bool]) -> Vec<Option<usize>> {
    let path = trace(left, right, live);
    let mut taken = vec![false; left.len()];
    let mut matches = vec![None; right.len()];
    let (mut i, mut j) = (0, 0);
    while i < left.len() && j < right.len() {
        let Some(step) = path.get(i * right.len() + j) else {
            break;
        };
        if *step == TAKE
            && let (Some(slot), Some(used)) = (matches.get_mut(j), taken.get_mut(i))
        {
            *slot = Some(i);
            *used = true;
        }
        if *step != SKIP_SOURCE {
            j = j.wrapping_add(1);
        }
        if *step != 0 {
            i = i.wrapping_add(1);
        }
    }
    // A moved live point outranks a previously removed visit at the same fix.
    for (slot, target) in matches.iter_mut().zip(right) {
        if slot.is_some_and(|k| live.get(k) != Some(&false)) {
            continue;
        }
        let candidate = left
            .iter()
            .enumerate()
            .filter(|(k, p)| taken.get(*k) == Some(&false) && p.same(target))
            .min_by_key(|(k, _)| live.get(*k) == Some(&false));
        if let Some((k, _)) = candidate
            && (slot.is_none() || live.get(k) != Some(&false))
        {
            if let Some(old) = slot.replace(k).and_then(|v| taken.get_mut(v)) {
                *old = false;
            }
            if let Some(used) = taken.get_mut(k) {
                *used = true;
            }
        }
    }
    matches
}
