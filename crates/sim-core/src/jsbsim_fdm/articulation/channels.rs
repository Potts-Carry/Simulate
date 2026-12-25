//! Optional JSBSim motion channels beyond the baseline flight controls and uniform gear.

use std::f64::consts::{PI, TAU};

use jsbsim::{Fdm, NodeId};

use super::AirframeArticulation;
use crate::BlockError;
use crate::airframe::MAX_DOORS;
use crate::instrument_panel::MAX_ENGINES;
use crate::jsbsim_fdm::fdm_error;

/// Nominal 100 % turbine fan shaft speed used to integrate visual fan rotation phase from N1.
const NOMINAL_FAN_RPM: f64 = 6_000.0;

#[derive(Debug, Clone, Copy)]
pub(super) struct MotionChannelNodes {
    gear_unit_pos_norm: [Option<NodeId>; 3],
    speed_brake_norm: Option<NodeId>,
    tailplane_rad: Option<NodeId>,
    reverser_pos_norm: [Option<NodeId>; MAX_ENGINES],
    reverser_angle_rad: [Option<NodeId>; MAX_ENGINES],
    reverser_max_angle_rad: [Option<NodeId>; MAX_ENGINES],
    reverser_flag: [Option<NodeId>; MAX_ENGINES],
    doors_norm: [Option<NodeId>; MAX_DOORS],
}

impl MotionChannelNodes {
    pub(super) fn resolve(fdm: &Fdm) -> Result<Self, BlockError> {
        let opt = |path: &str| fdm.node(path).map_err(fdm_error);
        let first_of = |a: &str, b: &str| -> Result<Option<NodeId>, BlockError> {
            match opt(a)? {
                Some(node) => Ok(Some(node)),
                None => opt(b),
            }
        };
        let shared_max_angle = opt("propulsion/reverser-max-angle-rad")?;
        let engines = |quantity: &str| -> Result<[Option<NodeId>; MAX_ENGINES], BlockError> {
            Ok([
                opt(&format!("propulsion/engine[0]/{quantity}"))?,
                opt(&format!("propulsion/engine[1]/{quantity}"))?,
                opt(&format!("propulsion/engine[2]/{quantity}"))?,
                opt(&format!("propulsion/engine[3]/{quantity}"))?,
            ])
        };
        let reverser_pos = |i: usize| {
            first_of(
                &format!("systems/reverser[{i}]/pos-norm"),
                &format!("propulsion/engine[{i}]/reverser-pos-norm"),
            )
        };
        let reverser_max = |i: usize| -> Result<Option<NodeId>, BlockError> {
            match opt(&format!("propulsion/engine[{i}]/reverser-max-angle-rad"))? {
                Some(node) => Ok(Some(node)),
                None => Ok(shared_max_angle),
            }
        };
        Ok(Self {
            gear_unit_pos_norm: [
                opt("gear/unit[0]/pos-norm")?,
                opt("gear/unit[1]/pos-norm")?,
                opt("gear/unit[2]/pos-norm")?,
            ],
            speed_brake_norm: first_of("fcs/speedbrake-pos-norm", "systems/speedbrake-pos-norm")?,
            tailplane_rad: first_of("fcs/tailplane-pos-rad", "fcs/stabilizer-pos-rad")?,
            reverser_pos_norm: [
                reverser_pos(0)?,
                reverser_pos(1)?,
                reverser_pos(2)?,
                reverser_pos(3)?,
            ],
            reverser_angle_rad: engines("reverser-angle-rad")?,
            reverser_max_angle_rad: [
                reverser_max(0)?,
                reverser_max(1)?,
                reverser_max(2)?,
                reverser_max(3)?,
            ],
            reverser_flag: engines("reverser")?,
            doors_norm: [
                opt("systems/door[0]/pos-norm")?,
                opt("systems/door[1]/pos-norm")?,
                opt("systems/door[2]/pos-norm")?,
                opt("systems/door[3]/pos-norm")?,
                opt("systems/door[4]/pos-norm")?,
                opt("systems/door[5]/pos-norm")?,
                opt("systems/door[6]/pos-norm")?,
                opt("systems/door[7]/pos-norm")?,
            ],
        })
    }

    pub(super) fn gear_unit_nodes(&self) -> [Option<NodeId>; 3] {
        self.gear_unit_pos_norm
    }

    pub(super) fn sample(
        &self,
        fdm: &mut Fdm,
        prev: &AirframeArticulation,
        out: &mut AirframeArticulation,
        step_dt: f64,
        gear_legs_held: bool,
    ) -> Result<(), BlockError> {
        let mut rd = |node: Option<NodeId>, fallback: f64| -> Result<f64, BlockError> {
            let value = match node {
                Some(id) => fdm.read_node(id).map_err(fdm_error)?,
                None => fallback,
            };
            Ok(if value.is_finite() { value } else { fallback })
        };
        let [g0, g1, g2] = self.gear_unit_pos_norm;
        let any_leg = g0.is_some() || g1.is_some() || g2.is_some();
        let u0 = rd(g0, out.gear_pos_norm)?.clamp(0.0, 1.0);
        let u1 = rd(g1, out.gear_pos_norm)?.clamp(0.0, 1.0);
        let u2 = rd(g2, out.gear_pos_norm)?.clamp(0.0, 1.0);
        let any_off_full =
            (u0 - 1.0).abs() > 1e-6 || (u1 - 1.0).abs() > 1e-6 || (u2 - 1.0).abs() > 1e-6;
        let per_leg_active =
            any_leg && (gear_legs_held || any_off_full || prev.gear_leg_pos_norm.is_some());
        out.gear_leg_pos_norm = per_leg_active.then_some([u0, u1, u2]);

        out.speed_brake_norm = rd(self.speed_brake_norm, 0.0)?.clamp(0.0, 1.0);
        out.tailplane_rad = rd(self.tailplane_rad, 0.0)?;

        for ((((slot, pos_node), angle_node), max_node), flag_node) in out
            .reverser_norm
            .iter_mut()
            .zip(self.reverser_pos_norm)
            .zip(self.reverser_angle_rad)
            .zip(self.reverser_max_angle_rad)
            .zip(self.reverser_flag)
        {
            *slot = if let Some(node) = pos_node {
                rd(Some(node), 0.0)?.clamp(0.0, 1.0)
            } else if let Some(node) = angle_node {
                let raw_max = rd(max_node, PI)?;
                let max_angle = if raw_max > 1e-6 { raw_max } else { PI };
                (rd(Some(node), 0.0)? / max_angle).clamp(0.0, 1.0)
            } else if let Some(node) = flag_node {
                if rd(Some(node), 0.0)? > 0.5 { 1.0 } else { 0.0 }
            } else {
                0.0
            };
        }

        for ((phase, prev_phase), readout) in out
            .fan_phase_rad
            .iter_mut()
            .zip(prev.fan_phase_rad)
            .zip(&out.gauges.engines)
        {
            let rpm = (readout.n1_pct.max(0.0) / 100.0) * NOMINAL_FAN_RPM;
            *phase = (prev_phase + (rpm * TAU / 60.0) * step_dt).rem_euclid(TAU);
        }

        for (slot, node) in out.doors_norm.iter_mut().zip(self.doors_norm) {
            *slot = rd(node, 0.0)?.clamp(0.0, 1.0);
        }
        Ok(())
    }
}
