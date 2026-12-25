//! JSBSim property nodes touched on every step, resolved once at model load.

use jsbsim::{Fdm, NodeId};

use super::articulation::ArticulationNodes;
use super::mass::MassNodes;
use super::system::SystemNodes;
use super::weather::WeatherNodes;
use super::{BLOCK, fdm_error};
use crate::BlockError;

/// The JSBSim properties the block touches each step, resolved once because
/// a path lookup per frame is what the core promises never to need.
#[derive(Debug, Clone, Copy)]
pub(super) struct Nodes {
    pub(super) aileron: NodeId,
    pub(super) elevator: NodeId,
    pub(super) rudder: NodeId,
    pub(super) throttle: NodeId,
    pub(super) velocity_body: [NodeId; 3],
    pub(super) rate_body: [NodeId; 3],
    pub(super) h_agl_ft: NodeId,
    pub(super) terrain_elevation_asl_ft: NodeId,
    pub(super) wind_ned_fps: [NodeId; 3],
    pub(super) system: SystemNodes,
    pub(super) articulation: ArticulationNodes,
    pub(super) mass: MassNodes,
    pub(super) weather: WeatherNodes,
}

impl Nodes {
    pub(super) fn resolve(fdm: &Fdm) -> Result<Self, BlockError> {
        let node = |path: &'static str| {
            fdm.node(path)
                .map_err(fdm_error)?
                .ok_or(BlockError::InputOutOfRange {
                    block: BLOCK,
                    input: "aircraft",
                    detail: format!("the loaded aircraft has no property {path}"),
                })
        };
        Ok(Self {
            aileron: node("fcs/aileron-cmd-norm")?,
            elevator: node("fcs/elevator-cmd-norm")?,
            rudder: node("fcs/rudder-cmd-norm")?,
            throttle: node("fcs/throttle-cmd-norm")?,
            velocity_body: [
                node("velocities/u-fps")?,
                node("velocities/v-fps")?,
                node("velocities/w-fps")?,
            ],
            rate_body: [
                node("velocities/p-rad_sec")?,
                node("velocities/q-rad_sec")?,
                node("velocities/r-rad_sec")?,
            ],
            h_agl_ft: node("position/h-agl-ft")?,
            terrain_elevation_asl_ft: node("position/terrain-elevation-asl-ft")?,
            wind_ned_fps: [
                node("atmosphere/wind-north-fps")?,
                node("atmosphere/wind-east-fps")?,
                node("atmosphere/wind-down-fps")?,
            ],
            system: SystemNodes::resolve(fdm)?,
            articulation: ArticulationNodes::resolve(fdm)?,
            mass: MassNodes::resolve(fdm)?,
            weather: WeatherNodes::resolve(fdm)?,
        })
    }
}
