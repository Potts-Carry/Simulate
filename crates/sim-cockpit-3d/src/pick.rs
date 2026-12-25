//! Allocation-free ray-OBB picking against live transformed cockpit controls and guards.

use glam::{DMat4, DVec3};
use sim_aircraft_systems::{ControlId, Positions};

use crate::geometry::{CockpitScene, Obb};
use crate::pose::PoseBuffer;

/// Tolerance when checking whether a smaller touch box lies inside an enclosing parent box.
const NEST_EPS_M: f64 = 1e-4;
/// Volume ratio required for a nested box to take priority over an enclosing box.
const NEST_VOLUME_RATIO: f64 = 0.99;

/// A ray in the USD airframe rest coordinate frame (metres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Ray origin in airframe coordinates.
    pub origin: DVec3,
    /// Ray direction (need not be unit length; normalized before testing).
    pub direction: DVec3,
}

/// Which part of a control was intersected by a ray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    /// The control's own handle, bat, cap, knob, wheel, or button.
    Control,
    /// A physical cover or wire guard over the control.
    Guard,
}

/// The winning intersection from [`CockpitScene::pick`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickHit {
    /// Control identifier in the cockpit inventory.
    pub control: ControlId,
    /// Whether the ray hit the control or its physical guard.
    pub target: HitTarget,
    /// Distance along the normalized ray to the entry point, metres.
    pub distance_m: f64,
    /// Hit point in airframe rest coordinates, metres.
    pub point: DVec3,
}

#[derive(Debug, Clone, Copy)]
struct Candidate {
    control: ControlId,
    target: HitTarget,
    t_enter: f64,
    t_exit: f64,
    volume: f64,
}

/// Slab intersection against an OBB transformed by a rigid matrix `world`.
fn ray_obb(origin: DVec3, dir: DVec3, obb: Obb, world: DMat4) -> Option<(f64, f64)> {
    let centre = world.transform_point3(obb.centre);
    let delta = centre - origin;
    let mut t_min = 0.0_f64;
    let mut t_max = f64::INFINITY;
    for (&axis_local, half) in obb.axes.iter().zip(obb.half.to_array()) {
        let axis = world.transform_vector3(axis_local).normalize_or_zero();
        let e = axis.dot(delta);
        let f = axis.dot(dir);
        if f.abs() > 1e-12 {
            let mut t1 = (e - half) / f;
            let mut t2 = (e + half) / f;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return None;
            }
        } else if -e - half > 0.0 || -e + half < 0.0 {
            return None;
        }
    }
    (t_max >= 0.0).then_some((t_min, t_max))
}

fn beats(cand: Candidate, best: Candidate) -> bool {
    let cand_inside_best =
        cand.t_enter >= best.t_enter - NEST_EPS_M && cand.t_enter <= best.t_exit + NEST_EPS_M;
    if cand_inside_best && cand.volume < best.volume * NEST_VOLUME_RATIO {
        return true;
    }
    let best_inside_cand =
        best.t_enter >= cand.t_enter - NEST_EPS_M && best.t_enter <= cand.t_exit + NEST_EPS_M;
    if best_inside_cand && best.volume < cand.volume * NEST_VOLUME_RATIO {
        return false;
    }
    match cand.t_enter.total_cmp(&best.t_enter) {
        std::cmp::Ordering::Less => true,
        std::cmp::Ordering::Greater => false,
        std::cmp::Ordering::Equal => match cand.volume.total_cmp(&best.volume) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Greater => false,
            std::cmp::Ordering::Equal => cand.control < best.control,
        },
    }
}

fn consider(best: &mut Option<Candidate>, cand: Candidate) {
    match *best {
        None => *best = Some(cand),
        Some(prev) if beats(cand, prev) => *best = Some(cand),
        Some(_) => {}
    }
}

impl CockpitScene {
    /// Picks the nearest visible control or guard along `ray` using live poses in `poses`.
    ///
    /// A closed cover or wire guard hides its underlying switch and returns
    /// [`HitTarget::Guard`]. When a smaller touch box lies inside an enclosing parent box,
    /// the smaller box wins. Performs no heap allocations.
    #[must_use]
    pub fn pick(&self, ray: Ray, positions: &Positions, poses: &PoseBuffer) -> Option<PickHit> {
        if !ray.origin.is_finite() || !ray.direction.is_finite() {
            return None;
        }
        let len_sq = ray.direction.length_squared();
        if len_sq <= 1e-18 {
            return None;
        }
        let dir = ray.direction / len_sq.sqrt();
        let mut best: Option<Candidate> = None;

        for (ctrl_idx, ctrl) in self.controls.iter().enumerate() {
            let Some(standing) = positions.standing(ctrl.id) else {
                continue;
            };
            let parent_xf = poses
                .control_parent_transforms
                .get(ctrl_idx)
                .copied()
                .unwrap_or(DMat4::IDENTITY);
            let guard_local = poses
                .guard_transforms
                .get(ctrl_idx)
                .copied()
                .unwrap_or(DMat4::IDENTITY);

            if test_guard(
                ctrl,
                standing.guard_open,
                ray.origin,
                dir,
                parent_xf * guard_local,
                &mut best,
            ) {
                continue;
            }
            test_touches(
                ctrl,
                ray.origin,
                dir,
                parent_xf,
                guard_local,
                poses,
                &mut best,
            );
        }

        best.map(|hit| PickHit {
            control: hit.control,
            target: hit.target,
            distance_m: hit.t_enter,
            point: ray.origin + dir * hit.t_enter,
        })
    }
}

/// Tests a control's guard touch box; returns `true` when a shut guard blocks the switch.
fn test_guard(
    ctrl: &crate::geometry::CompiledControl,
    guard_open: bool,
    origin: DVec3,
    dir: DVec3,
    world: DMat4,
    best: &mut Option<Candidate>,
) -> bool {
    let Some(guard) = &ctrl.guard else {
        return false;
    };
    if (!guard.shares_control_prims || guard.blocks_when_shut)
        && let Some(obb) = guard.touch
        && let Some((t_enter, t_exit)) = ray_obb(origin, dir, obb, world)
    {
        consider(
            best,
            Candidate {
                control: ctrl.id,
                target: HitTarget::Guard,
                t_enter,
                t_exit,
                volume: obb.volume,
            },
        );
    }
    guard.blocks_when_shut && !guard_open
}

fn test_touches(
    ctrl: &crate::geometry::CompiledControl,
    origin: DVec3,
    dir: DVec3,
    parent_xf: DMat4,
    guard_local: DMat4,
    poses: &PoseBuffer,
    best: &mut Option<Candidate>,
) {
    for touch in &ctrl.touches {
        let base_xf = touch
            .motion_slot
            .and_then(|slot| poses.motion_transforms.get(slot).copied())
            .unwrap_or(parent_xf);
        let world = if touch.shares_guard {
            base_xf * guard_local
        } else {
            base_xf
        };
        if let Some((t_enter, t_exit)) = ray_obb(origin, dir, touch.obb, world) {
            consider(
                best,
                Candidate {
                    control: ctrl.id,
                    target: HitTarget::Control,
                    t_enter,
                    t_exit,
                    volume: touch.obb.volume,
                },
            );
        }
    }
}
