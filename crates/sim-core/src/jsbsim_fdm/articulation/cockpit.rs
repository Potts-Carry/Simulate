//! The flight model's control commands the cockpit's controls are drawn from.

use jsbsim::{Fdm, NodeId};

use crate::airframe::{CockpitControls, FlapSelector};
use crate::jsbsim_fdm::fdm_error;
use crate::{BlockError, SystemControls};

/// The command properties of the flight controls, up to four engines' levers, the
/// trims, the flaps and the gear. JSBSim's elevator and rudder commands run
/// opposite to the pilot's column and pedals.
#[derive(Debug, Clone, Copy)]
pub(super) struct CockpitCommandNodes {
    aileron: Option<NodeId>,
    elevator: Option<NodeId>,
    rudder: Option<NodeId>,
    throttle: [Option<NodeId>; 4],
    advance: [Option<NodeId>; 4],
    mixture: [Option<NodeId>; 4],
    trim: [Option<NodeId>; 3],
    flaps: Option<NodeId>,
    speed_brake: Option<NodeId>,
    gear: Option<NodeId>,
    brake_left: Option<NodeId>,
    brake_right: Option<NodeId>,
    parking_brake: Option<NodeId>,
}

impl CockpitCommandNodes {
    pub(super) fn resolve(fdm: &Fdm) -> Result<Self, BlockError> {
        let opt = |path: &str| fdm.node(path).map_err(fdm_error);
        let quad = |path: &str| -> Result<[Option<NodeId>; 4], BlockError> {
            Ok([
                opt(path)?,
                opt(&format!("{path}[1]"))?,
                opt(&format!("{path}[2]"))?,
                opt(&format!("{path}[3]"))?,
            ])
        };
        let parking_brake = match opt("fcs/parking-brake-cmd-norm")? {
            Some(node) => Some(node),
            None => opt("systems/parking-brake-norm")?,
        };
        Ok(Self {
            aileron: opt("fcs/aileron-cmd-norm")?,
            elevator: opt("fcs/elevator-cmd-norm")?,
            rudder: opt("fcs/rudder-cmd-norm")?,
            throttle: quad("fcs/throttle-cmd-norm")?,
            advance: quad("fcs/advance-cmd-norm")?,
            mixture: quad("fcs/mixture-cmd-norm")?,
            trim: [
                opt("fcs/roll-trim-cmd-norm")?,
                opt("fcs/pitch-trim-cmd-norm")?,
                opt("fcs/yaw-trim-cmd-norm")?,
            ],
            flaps: opt("fcs/flap-cmd-norm")?,
            speed_brake: opt("fcs/speedbrake-cmd-norm")?,
            gear: opt("gear/gear-cmd-norm")?,
            brake_left: opt("fcs/left-brake-cmd-norm")?,
            brake_right: opt("fcs/right-brake-cmd-norm")?,
            parking_brake,
        })
    }

    /// The controls as commanded; absent higher-index engine levers mirror the
    /// first, and a missing property reads as the lever's rest position.
    pub(super) fn read(
        &self,
        fdm: &mut Fdm,
        system: SystemControls,
    ) -> Result<CockpitControls, BlockError> {
        let mut rd = |n: Option<NodeId>, fallback: f64| -> Result<f64, BlockError> {
            let v = n.map_or(Ok(fallback), |id| fdm.read_node(id).map_err(fdm_error))?;
            Ok(if v.is_finite() { v } else { fallback })
        };
        let mut four = |[a, b, c, d]: [Option<NodeId>; 4],
                        rest: f64|
         -> Result<([f64; 2], [f64; 2]), BlockError> {
            let first = rd(a, rest)?.clamp(0.0, 1.0);
            let second = rd(b, first)?.clamp(0.0, 1.0);
            let third = rd(c, first)?.clamp(0.0, 1.0);
            let fourth = rd(d, first)?.clamp(0.0, 1.0);
            Ok(([first, second], [third, fourth]))
        };
        let (throttle_norm, throttle_extra) = four(self.throttle, 0.0)?;
        let (prop_norm, prop_extra) = four(self.advance, 1.0)?;
        let (mixture_norm, mixture_extra) = four(self.mixture, 1.0)?;
        let axis = |v: f64| v.clamp(-1.0, 1.0);
        let [tr, tp, ty] = self.trim;
        let flap_cmd = rd(self.flaps, 0.0)?;
        Ok(CockpitControls {
            pitch_norm: axis(-rd(self.elevator, 0.0)?),
            roll_norm: axis(rd(self.aileron, 0.0)?),
            yaw_norm: axis(-rd(self.rudder, 0.0)?),
            throttle_norm,
            throttle_extra,
            prop_norm,
            prop_extra,
            mixture_norm,
            mixture_extra,
            trim_norm: [axis(rd(tr, 0.0)?), axis(rd(tp, 0.0)?), axis(rd(ty, 0.0)?)],
            flap_selector: FlapSelector::from_command(flap_cmd, system.flap_valve_closed),
            gear_lever_down: rd(self.gear, 1.0)? > 0.5,
            brake_norm: [
                rd(self.brake_left, 0.0)?.clamp(0.0, 1.0),
                rd(self.brake_right, 0.0)?.clamp(0.0, 1.0),
            ],
            parking_brake_norm: rd(self.parking_brake, 0.0)?.clamp(0.0, 1.0),
            flap_handle_norm: flap_cmd.clamp(0.0, 1.0),
            speed_brake_lever_norm: rd(self.speed_brake, 0.0)?.clamp(0.0, 1.0),
            ignition: system.magnetos.into(),
            glove_box_norm: system.glove_box_norm,
            canopy: system.canopy,
            map_light_aim_norm: 0.,
            // Handle positions are independent of the hatch angle. Both
            // handles rest against the bow in the open wing photographs.
            hatch_latch_norm: [0.; 2],
        })
    }
}
