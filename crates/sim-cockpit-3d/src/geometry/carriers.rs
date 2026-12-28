//! Carrier-chain resolution and topological ordering for nested cockpit controls.

use std::collections::{BTreeMap, VecDeque};

use glam::DVec3;

use super::flight::{self, FlightCarrier};
use super::{CompiledControl, CompiledMotion};
use crate::error::Cockpit3dError;
use crate::schema::ControlSpec;

/// Resolves `carried_by` lists to specific parent motion slots (picking the nearest motion
/// origin on multi-motion parents such as dual wheels or pedals) and to the parts that the
/// flight controls move, and returns a topological evaluation order where every control that
/// carries others precedes them.
///
/// A list may name the whole chain (the column and the wheel mounted on it) or only its
/// last link. The motion of a carrier already contains what carries it, so of a named
/// chain only the last link is kept: each motion moves a control once.
pub(super) fn resolve(
    specs: &[ControlSpec],
    id_to_idx: &BTreeMap<&str, usize>,
    flight_carriers: &[FlightCarrier],
    controls: &mut [CompiledControl],
    motions: &[CompiledMotion],
) -> Result<Vec<usize>, Cockpit3dError> {
    let mut parents: Vec<Vec<usize>> = Vec::with_capacity(specs.len());
    let anchors = anchors(controls, motions);

    for (child_idx, spec) in specs.iter().enumerate() {
        let child_anchor = anchors.get(child_idx).copied().flatten();
        let mut named = Vec::with_capacity(spec.carried_by.len());
        let mut resolved = Vec::with_capacity(spec.carried_by.len());
        let mut mounted_on = Vec::new();
        for carrier_name in &spec.carried_by {
            let last_link = !carries_another(carrier_name, &spec.carried_by, specs, id_to_idx);
            if let Some(&parent_idx) = id_to_idx.get(carrier_name.as_str()) {
                named.push(parent_idx);
                let parent_slot = pick_parent_motion(parent_idx, child_anchor, controls, motions);
                if let Some(slot) = parent_slot
                    && !resolved.contains(&slot)
                    && last_link
                {
                    resolved.push(slot);
                }
            } else if let Some(carrier) = flight::find(flight_carriers, carrier_name) {
                if !mounted_on.contains(&carrier) && last_link {
                    mounted_on.push(carrier);
                }
            } else {
                return Err(Cockpit3dError::UnknownCarrier {
                    control: spec.id.clone(),
                    carrier: carrier_name.clone(),
                });
            }
        }
        if let Some(ctrl) = controls.get_mut(child_idx) {
            ctrl.carriers = resolved;
            ctrl.on_flight_controls = !mounted_on.is_empty();
            ctrl.flight_carriers = mounted_on;
        }
        parents.push(named);
    }
    let order = topological_order(specs, &parents)?;
    for &idx in &order {
        let on_one_that_moves = parents.get(idx).is_some_and(|named| {
            let mut above = named.iter().filter_map(|&parent| controls.get(parent));
            above.any(|parent| parent.on_flight_controls)
        });
        if let Some(ctrl) = controls.get_mut(idx) {
            ctrl.on_flight_controls |= on_one_that_moves;
        }
    }
    Ok(order)
}

/// An order of the controls in which each comes after its `parents`.
fn topological_order(
    specs: &[ControlSpec],
    parents: &[Vec<usize>],
) -> Result<Vec<usize>, Cockpit3dError> {
    let n = specs.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_degree: Vec<usize> = parents.iter().map(Vec::len).collect();
    for (child_idx, named) in parents.iter().enumerate() {
        for &parent_idx in named {
            if let Some(list) = children.get_mut(parent_idx) {
                list.push(child_idx);
            }
        }
    }
    let mut queue = VecDeque::new();
    for (idx, &deg) in in_degree.iter().enumerate() {
        if deg == 0 {
            queue.push_back(idx);
        }
    }
    let mut order = Vec::with_capacity(n);
    while let Some(idx) = queue.pop_front() {
        order.push(idx);
        if let Some(list) = children.get(idx) {
            for &child in list {
                if let Some(deg) = in_degree.get_mut(child) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(child);
                    }
                }
            }
        }
    }
    if order.len() != n {
        let cyclic = in_degree
            .iter()
            .enumerate()
            .find(|(_, d)| **d > 0)
            .and_then(|(i, _)| specs.get(i))
            .map_or_else(|| "unknown".to_owned(), |s| s.id.clone());
        return Err(Cockpit3dError::CarrierCycle(cyclic));
    }
    Ok(order)
}

/// The point of each control that tells which motion of a carrier it sits on: the middle of
/// its first touch box, or else the origin of its first motion.
fn anchors(controls: &[CompiledControl], motions: &[CompiledMotion]) -> Vec<Option<DVec3>> {
    controls
        .iter()
        .map(|c| {
            c.touches.first().map(|t| t.obb.centre).or_else(|| {
                c.motion_slots
                    .first()
                    .and_then(|&slot| motions.get(slot))
                    .map(|m| m.axis.origin())
            })
        })
        .collect()
}

/// Whether the one called `carrier` itself carries, directly or through others, one of the
/// controls in `named`.
fn carries_another(
    carrier: &str,
    named: &[String],
    specs: &[ControlSpec],
    id_to_idx: &BTreeMap<&str, usize>,
) -> bool {
    let mut open: Vec<&str> = named.iter().map(String::as_str).collect();
    open.retain(|&name| name != carrier);
    let mut seen = vec![false; specs.len()];
    while let Some(name) = open.pop() {
        let Some(&idx) = id_to_idx.get(name) else {
            continue;
        };
        let (Some(mark), Some(spec)) = (seen.get_mut(idx), specs.get(idx)) else {
            continue;
        };
        if std::mem::replace(mark, true) {
            continue;
        }
        for above in &spec.carried_by {
            if above == carrier {
                return true;
            }
            open.push(above);
        }
    }
    false
}

fn pick_parent_motion(
    parent_idx: usize,
    child_anchor: Option<DVec3>,
    controls: &[CompiledControl],
    motions: &[CompiledMotion],
) -> Option<usize> {
    let parent = controls.get(parent_idx)?;
    if parent.motion_slots.len() <= 1 {
        return parent.motion_slots.first().copied();
    }
    let Some(anchor) = child_anchor else {
        return parent.motion_slots.first().copied();
    };
    parent.motion_slots.iter().copied().min_by(|&a, &b| {
        let da = motions
            .get(a)
            .map_or(f64::INFINITY, |m| m.axis.origin().distance_squared(anchor));
        let db = motions
            .get(b)
            .map_or(f64::INFINITY, |m| m.axis.origin().distance_squared(anchor));
        da.total_cmp(&db)
    })
}
