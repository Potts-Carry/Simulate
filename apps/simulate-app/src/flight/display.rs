//! Sub-tick display interpolation: the window draws the vehicle between its last two
//! physics steps, so a `120 Hz` plant looks continuous at any frame rate.

use std::f64::consts::TAU;

use glam::DVec3;
use sim_core::{AirframeArticulation, CameraPoseEcef, VehicleState, interpolate_vehicle_state};

use super::Flight;
use super::mode::Mode;
use super::rewind::seconds;

/// The vehicle `phase` (`0..=1`) of the way from `prev` to `curr`.
pub(super) fn interpolate(prev: &VehicleState, curr: &VehicleState, phase: f64) -> VehicleState {
    let t = if phase.is_finite() { phase } else { 1.0 };
    interpolate_vehicle_state(prev, curr, t)
}

/// `articulation` with the propellers advanced `phase` of one `period_s` step at their RPMs.
pub(super) fn advance_propeller(
    mut articulation: AirframeArticulation,
    phase: f64,
    period_s: f64,
) -> AirframeArticulation {
    let dt = phase.clamp(0.0, 1.0) * period_s;
    let step = |phase_rad: f64, rpm: f64, sense: f64, feathered: bool| {
        let adv = dt * rpm * TAU / 60.0;
        if adv.is_finite() && !feathered {
            (phase_rad + sense * adv).rem_euclid(TAU)
        } else {
            phase_rad
        }
    };
    let [f0, f1] = articulation.propeller_feathered;
    let [f2, f3] = articulation.propeller_feathered_extra;
    articulation.propeller_phase_rad = step(
        articulation.propeller_phase_rad,
        articulation.propeller_rpm,
        articulation.propeller_sense,
        f0,
    );
    articulation.propeller_right.phase_rad = step(
        articulation.propeller_right.phase_rad,
        articulation.propeller_right.rpm,
        articulation.propeller_right.sense,
        f1,
    );
    let [mut s2, mut s3] = articulation.propeller_extra;
    s2.phase_rad = step(s2.phase_rad, s2.rpm, s2.sense, f2);
    s3.phase_rad = step(s3.phase_rad, s3.rpm, s3.sense, f3);
    articulation.propeller_extra = [s2, s3];
    articulation
}

/// `pose`, rigidly attached to `exact`, carried onto `display`: the same body-frame lever arm
/// and relative rotation, so a scenario's eye follows the interpolated airframe.
pub(super) fn reanchor(
    pose: CameraPoseEcef,
    exact: &VehicleState,
    display: &VehicleState,
) -> CameraPoseEcef {
    let to_body = exact.attitude.inverse();
    let lever_body: DVec3 = to_body * (pose.position_ecef - exact.position_ecef);
    let relative = to_body * pose.orientation;
    CameraPoseEcef {
        position_ecef: display.position_ecef + display.attitude * lever_body,
        orientation: (display.attitude * relative).normalize(),
    }
}

impl Flight {
    /// The vehicle as the window draws it: interpolated between the last two physics steps by
    /// the step clock's sub-tick phase. Physics and tests read [`Self::vehicle_state`].
    #[must_use]
    pub fn display_vehicle_state(&self) -> VehicleState {
        match &self.mode {
            Mode::Free { world, .. } => world.display_state(),
            Mode::Scenario(run) => {
                interpolate(&self.prev_vehicle, &run.vehicle(), self.steps.phase())
            }
            Mode::Space(world) => {
                interpolate(&self.prev_vehicle, &world.vehicle(), self.steps.phase())
            }
        }
    }

    /// Ellipsoidal height of the ground under the displayed vehicle, where the surface
    /// knows it.
    #[must_use]
    pub fn display_ground_height_m(&self) -> Option<f64> {
        let position = self.display_vehicle_state().position_ecef;
        self.surface
            .ellipsoidal_ground_m(&sim_geo::ecef_to_geodetic(position))
    }

    /// Sub-step display phase in `[0, 1)`: how far the master clock has run past the last
    /// completed physics step, in plant periods.
    pub(super) fn display_phase(&self) -> f64 {
        match &self.mode {
            Mode::Free { world, .. } => world.display_phase(),
            Mode::Scenario(_) | Mode::Space(_) => self.steps.phase(),
        }
    }

    /// Lets the outside views follow the vehicle as it is drawn now, on the simulated time
    /// it is drawn at.
    pub(super) fn track_outside_views(&mut self) {
        let behind_s = (1.0 - self.display_phase()) * self.mode.period().as_seconds();
        let shown = self.display_vehicle_state();
        self.spectator.track(seconds(self.now()) - behind_s, &shown);
    }
}
