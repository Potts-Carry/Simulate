//! Reusable pose buffer and zero-allocation evaluation of moving cockpit parts.

use glam::{DMat4, DQuat};
use sim_aircraft_systems::Positions;
use sim_core::CockpitControls;

use crate::geometry::{CockpitScene, MotionAxis};

/// Preallocated world-space delta transforms (in USD airframe rest frame) for every
/// motion, guard, carrier chain, and animated prim in a [`CockpitScene`].
#[derive(Debug, Clone, Default)]
pub struct PoseBuffer {
    pub(crate) motion_transforms: Vec<DMat4>,
    pub(crate) guard_transforms: Vec<DMat4>,
    pub(crate) control_parent_transforms: Vec<DMat4>,
    pub(crate) prim_transforms: Vec<DMat4>,
    pub(crate) flight_controls_hidden: bool,
}

impl PoseBuffer {
    /// Takes the controls that are mounted on the flight controls out of reach while these are
    /// `hidden` from the crew's view, or gives them back. A ray then finds what is behind them.
    pub fn hide_flight_controls(&mut self, hidden: bool) {
        self.flight_controls_hidden = hidden;
    }

    /// Transform for the USD prim at `index` (`CockpitScene::prim_index`).
    #[must_use]
    pub fn prim_transform(&self, index: usize) -> Option<DMat4> {
        self.prim_transforms.get(index).copied()
    }

    /// Dense slice of all animated prim transforms in [`CockpitScene::prim_paths`] order.
    #[must_use]
    pub fn prim_transforms(&self) -> &[DMat4] {
        &self.prim_transforms
    }
}

pub(crate) fn motion_matrix(axis: MotionAxis, amount: f64) -> DMat4 {
    match axis {
        MotionAxis::Turn { origin, axis } => {
            DMat4::from_translation(origin)
                * DMat4::from_quat(DQuat::from_axis_angle(axis, amount))
                * DMat4::from_translation(-origin)
        }
        MotionAxis::Slide { axis, .. } => DMat4::from_translation(axis * amount),
    }
}

impl CockpitScene {
    /// Evaluates every control, guard, carrier chain, and USD prim delta transform for
    /// `positions` and the column and wheel as in `flight_controls` into `buf`. Does not
    /// allocate once `buf` has been sized for this scene.
    ///
    /// `flight_controls` are those that the aircraft is drawn with: the transform of a prim
    /// on a carrier contains the carrier's motion, in place of the joints of the prim.
    pub fn evaluate(
        &self,
        positions: &Positions,
        flight_controls: &CockpitControls,
        buf: &mut PoseBuffer,
    ) {
        buf.motion_transforms
            .resize(self.motions.len(), DMat4::IDENTITY);
        buf.guard_transforms
            .resize(self.controls.len(), DMat4::IDENTITY);
        buf.control_parent_transforms
            .resize(self.controls.len(), DMat4::IDENTITY);
        buf.prim_transforms
            .resize(self.prim_paths.len(), DMat4::IDENTITY);
        buf.prim_transforms.fill(DMat4::IDENTITY);

        for &ctrl_idx in &self.topo_order {
            let Some(ctrl) = self.controls.get(ctrl_idx) else {
                continue;
            };
            let Some(standing) = positions.standing(ctrl.id) else {
                continue;
            };
            let mut parent_xf = DMat4::IDENTITY;
            for &carrier in &ctrl.flight_carriers {
                if let Some(carrier) = self.flight_carriers.get(carrier) {
                    parent_xf *= carrier.transform(flight_controls);
                }
            }
            for &carrier_slot in &ctrl.carriers {
                if let Some(&m) = buf.motion_transforms.get(carrier_slot) {
                    parent_xf *= m;
                }
            }
            if let Some(slot) = buf.control_parent_transforms.get_mut(ctrl_idx) {
                *slot = parent_xf;
            }
            let guard_local = ctrl.guard.as_ref().and_then(|g| g.motion).map_or(
                DMat4::IDENTITY,
                |(axis, shut, open)| {
                    motion_matrix(axis, if standing.guard_open { open } else { shut })
                },
            );
            if let Some(slot) = buf.guard_transforms.get_mut(ctrl_idx) {
                *slot = guard_local;
            }
            for &m_slot in &ctrl.motion_slots {
                let Some(motion) = self.motions.get(m_slot) else {
                    continue;
                };
                let amount = motion.travel.eval(standing.at);
                let world_m = parent_xf * motion_matrix(motion.axis, amount);
                if let Some(dst) = buf.motion_transforms.get_mut(m_slot) {
                    *dst = world_m;
                }
                for (&prim_idx, &shared) in
                    motion.prim_indices.iter().zip(&motion.shared_with_guard)
                {
                    if let Some(dst) = buf.prim_transforms.get_mut(prim_idx) {
                        *dst = if shared {
                            world_m * guard_local
                        } else {
                            world_m
                        };
                    }
                }
            }
            if let Some(guard) = &ctrl.guard {
                let guard_world = parent_xf * guard_local;
                for &prim_idx in &guard.separate_prim_indices {
                    if let Some(dst) = buf.prim_transforms.get_mut(prim_idx) {
                        *dst = guard_world;
                    }
                }
            }
        }
    }

    /// Iterates `(prim_path, delta_transform)` over all animated prims in `buf`.
    pub fn prim_poses<'a>(&'a self, buf: &'a PoseBuffer) -> impl Iterator<Item = (&'a str, DMat4)> {
        self.prim_paths
            .iter()
            .map(String::as_str)
            .zip(buf.prim_transforms.iter().copied())
    }
}
