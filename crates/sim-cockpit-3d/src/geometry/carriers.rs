//! Carrier-chain resolution and topological ordering for nested cockpit controls.

use std::collections::{BTreeMap, VecDeque};

use glam::DVec3;

use super::{CompiledControl, CompiledMotion};
use crate::error::Cockpit3dError;
use crate::schema::ControlSpec;

/// Resolves `carried_by` lists to specific parent motion slots (picking the nearest motion
/// origin on multi-motion parents such as dual wheels or pedals) and returns a topological
/// evaluation order where every carrier precedes its children.
pub(super) fn resolve(
    specs: &[ControlSpec],
    id_to_idx: &BTreeMap<&str, usize>,
    controls: &mut [CompiledControl],
    motions: &[CompiledMotion],
) -> Result<Vec<usize>, Cockpit3dError> {
    let n = controls.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_degree: Vec<usize> = vec![0; n];

    let anchors: Vec<Option<DVec3>> = controls
        .iter()
        .map(|c| {
            c.touches.first().map(|t| t.obb.centre).or_else(|| {
                c.motion_slots
                    .first()
                    .and_then(|&slot| motions.get(slot))
                    .map(|m| m.axis.origin())
            })
        })
        .collect();

    for (child_idx, spec) in specs.iter().enumerate() {
        let child_anchor = anchors.get(child_idx).copied().flatten();
        let mut resolved = Vec::with_capacity(spec.carried_by.len());
        for carrier_name in &spec.carried_by {
            let Some(&parent_idx) = id_to_idx.get(carrier_name.as_str()) else {
                return Err(Cockpit3dError::UnknownCarrier {
                    control: spec.id.clone(),
                    carrier: carrier_name.clone(),
                });
            };
            let parent_slot = pick_parent_motion(parent_idx, child_anchor, controls, motions);
            if let Some(slot) = parent_slot {
                resolved.push(slot);
            }
            if let Some(list) = children.get_mut(parent_idx) {
                list.push(child_idx);
            }
            if let Some(deg) = in_degree.get_mut(child_idx) {
                *deg = deg.wrapping_add(1);
            }
        }
        if let Some(ctrl) = controls.get_mut(child_idx) {
            ctrl.carriers = resolved;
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
