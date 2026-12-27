//! What ends a flight into the ground: the aircraft stops where its centre of gravity
//! went under.
//!
//! JSBSim's contacts are springs and dampers under the airframe that push straight up. Where
//! the ground climbs faster than they lift the aircraft, as on a mountain face, they stay
//! compressed, and their dampers then push harder on every step until the state is no longer a
//! number. No airframe is whole by then, so the flight ends before the contacts see it.

use glam::{DMat3, DVec3, EulerRot};
use sim_geo::{Geodetic, LocalFrame, ecef_to_geodetic};

use super::{JsbsimFdmBlock, METRES_PER_FOOT, fdm_error};
use crate::instrument_panel::MAX_ENGINES;
use crate::{BlockError, EngineStatus, VehicleState};

/// Heading, pitch and bank of `state` at `position`, radians.
fn heading_pitch_bank(state: &VehicleState, position: &Geodetic) -> (f64, f64, f64) {
    let frame = LocalFrame::at(position);
    let ned_to_ecef = DMat3::from_cols(frame.north(), frame.east(), -frame.up());
    let body_to_ned = ned_to_ecef.transpose() * DMat3::from_quat(state.attitude);
    body_to_ned.to_euler(EulerRot::ZYX)
}

impl JsbsimFdmBlock {
    /// Whether the aircraft flew into the ground. It then stays where it is, still and with
    /// its engines stopped, until a snapshot from before the crash is restored.
    #[must_use]
    pub const fn crashed(&self) -> bool {
        self.latest.crashed
    }

    /// Height of the centre of gravity above `ground_m` on the ellipsoid, metres.
    pub(super) fn height_over_m(&self, ground_m: f64) -> f64 {
        ecef_to_geodetic(self.latest.output.position_ecef).height_m - ground_m
    }

    /// Whether the ground this block was last given is above the centre of gravity.
    pub(super) fn is_under_ground(&self) -> bool {
        self.last_ground_sync_m
            .is_some_and(|ground_m| self.height_over_m(ground_m) < 0.0)
    }

    /// Stops the aircraft and its engines where it is, as [`Self::crashed`] then says.
    ///
    /// The initial conditions are run again at rest, so the instruments that read the flight
    /// model show an aircraft standing still too.
    pub(super) fn crash(&mut self) -> Result<(), BlockError> {
        let state = self.latest.output;
        let position = ecef_to_geodetic(state.position_ecef);
        let (heading, pitch, bank) = heading_pitch_bank(&state, &position);
        for (path, value) in [
            ("ic/vt-fps", 0.0),
            ("ic/lat-geod-deg", position.lat_rad.to_degrees()),
            ("ic/long-gc-deg", position.lon_rad.to_degrees()),
            ("ic/h-sl-ft", position.height_m / METRES_PER_FOOT),
            ("ic/psi-true-deg", heading.to_degrees()),
            ("ic/theta-deg", pitch.to_degrees()),
            ("ic/phi-deg", bank.to_degrees()),
            ("ic/p-rad_sec", 0.0),
            ("ic/q-rad_sec", 0.0),
            ("ic/r-rad_sec", 0.0),
        ] {
            self.fdm.set_property(path, value).map_err(fdm_error)?;
        }
        self.fdm.run_ic().map_err(fdm_error)?;
        self.nodes.system.stop_engines(&mut self.fdm)?;
        self.capture(0.0)?;
        self.latest.output = VehicleState {
            velocity_ecef: DVec3::ZERO,
            angular_rate_body: DVec3::ZERO,
            ..state
        };
        self.latest.engines = [EngineStatus::default(); MAX_ENGINES];
        self.latest.crashed = true;
        Ok(())
    }
}
