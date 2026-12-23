//! A steady-handed operator for cameras that watch the vehicle from outside.
//!
//! [`VirtualCameraSpec::pose_and_intrinsics_on`] is a pure function of one vehicle state,
//! so an outside camera copies every gust: a chase eye 22 m aft swings the whole horizon
//! with the nose, and a flyby observer measured along the instantaneous track moves tens
//! of metres when the track wanders by a tenth of a degree. [`SpectatorRig`] keeps the
//! vehicle's exact position but follows its attitude and velocity through a two-stage
//! low-pass filter, and leaves a flyby observer standing where it was put.

use glam::{DQuat, DVec3};
use sim_geo::{BodyEllipsoid, SensorIntrinsics};

use super::placement::{flyby_pose_from, flyby_station_ahead};
use super::{AirframeVisibility, FlybyTracker, VirtualCameraSpec};
use crate::{BlockError, CameraPoseEcef, VehicleState};

/// Time constant of each attitude stage for small angles (`s`): well under the
/// `0.3..=1.5 Hz` of gusts and dutch roll.
const CALM_TAU_S: f64 = 1.2;
/// Time constant of each attitude stage in a deliberate manoeuvre (`s`), so a steep turn
/// does not leave the camera looking at the vehicle's side.
const MANOEUVRE_TAU_S: f64 = 0.35;
/// Lag angles (`rad`) between which the camera goes from calm to following a manoeuvre.
const CALM_LAG_RAD: f64 = 0.05;
const MANOEUVRE_LAG_RAD: f64 = 0.28;
/// Time constant of each velocity stage (`s`), which only leads the aim.
const VELOCITY_TAU_S: f64 = 0.8;
/// Longest gap (`s`) the filter carries over. After a longer one it starts again from the
/// vehicle, as it does when time runs backwards.
const MAX_GAP_S: f64 = 1.0;
/// Distance (`m`) beyond what its speed explains that marks a respawned vehicle.
const TELEPORT_M: f64 = 200.0;
/// How far past its starting range a vehicle recedes before the observer moves on.
const STATION_REACH: f64 = 1.12;

/// Follows one vehicle for outside cameras. The same states at the same times give the
/// same views, and a new or reset rig sees the vehicle exactly as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpectatorRig {
    seen: Option<Seen>,
    station: Option<Station>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    time_s: f64,
    position_ecef: DVec3,
    attitude: [DQuat; 2],
    velocity_ecef: [DVec3; 2],
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Station {
    tracker: FlybyTracker,
    observer_ecef: DVec3,
}

impl Seen {
    const fn at(time_s: f64, vehicle: &VehicleState) -> Self {
        Self {
            time_s,
            position_ecef: vehicle.position_ecef,
            attitude: [vehicle.attitude; 2],
            velocity_ecef: [vehicle.velocity_ecef; 2],
        }
    }

    /// Whether `vehicle` at `time_s` carries on from this one.
    fn continues(&self, time_s: f64, vehicle: &VehicleState) -> bool {
        let dt = time_s - self.time_s;
        let [_, velocity] = self.velocity_ecef;
        let speed = velocity.length().max(vehicle.velocity_ecef.length());
        let moved = (vehicle.position_ecef - self.position_ecef).length();
        (0.0..=MAX_GAP_S).contains(&dt) && moved <= TELEPORT_M + 2.0 * speed * dt
    }

    fn followed(self, time_s: f64, vehicle: &VehicleState) -> Self {
        let dt = time_s - self.time_s;
        if dt <= 0.0 {
            return self;
        }
        let [first, second] = self.attitude;
        let first = follow_attitude(first, vehicle.attitude, dt);
        let second = follow_attitude(second, first, dt);
        let blend = 1.0 - (-dt / VELOCITY_TAU_S).exp();
        let [v_first, v_second] = self.velocity_ecef;
        let v_first = v_first.lerp(vehicle.velocity_ecef, blend);
        Self {
            time_s,
            position_ecef: vehicle.position_ecef,
            attitude: [first, second],
            velocity_ecef: [v_first, v_second.lerp(v_first, blend)],
        }
    }
}

/// `from` turned towards `to` over `dt_s`, faster the further behind it is.
fn follow_attitude(from: DQuat, to: DQuat, dt_s: f64) -> DQuat {
    let lag_rad = 2.0 * from.dot(to).abs().min(1.0).acos();
    let t = ((lag_rad - CALM_LAG_RAD) / (MANOEUVRE_LAG_RAD - CALM_LAG_RAD)).clamp(0.0, 1.0);
    let urgency = t * t * (3.0 - 2.0 * t);
    let tau_s = CALM_TAU_S + (MANOEUVRE_TAU_S - CALM_TAU_S) * urgency;
    from.slerp(to, 1.0 - (-dt_s / tau_s).exp()).normalize()
}

impl SpectatorRig {
    /// Forgets the vehicle, so the next view starts from it exactly.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Follows `vehicle` to simulated time `time_s`. Repeating a time changes nothing.
    pub fn track(&mut self, time_s: f64, vehicle: &VehicleState) {
        if !(time_s.is_finite()
            && vehicle.position_ecef.is_finite()
            && vehicle.velocity_ecef.is_finite()
            && vehicle.attitude.is_finite())
        {
            return self.reset();
        }
        self.seen = Some(match self.seen {
            Some(seen) if seen.continues(time_s, vehicle) => seen.followed(time_s, vehicle),
            _ => {
                self.station = None;
                Seen::at(time_s, vehicle)
            }
        });
    }

    /// `vehicle` as an outside camera follows it: its own position, with the steadied
    /// attitude and velocity.
    #[must_use]
    pub fn steadied(&self, vehicle: &VehicleState) -> VehicleState {
        self.seen.map_or(*vehicle, |seen| {
            let [_, attitude] = seen.attitude;
            let [_, velocity_ecef] = seen.velocity_ecef;
            VehicleState {
                attitude,
                velocity_ecef,
                ..*vehicle
            }
        })
    }

    /// [`VirtualCameraSpec::pose_and_intrinsics_on`], steadied when `spec` watches from
    /// outside the airframe. Mounted sensors and eyes aboard keep their exact pose.
    pub fn pose_and_intrinsics_on(
        &mut self,
        spec: &VirtualCameraSpec,
        body: &BodyEllipsoid,
        vehicle: &VehicleState,
        cg_body_m: DVec3,
    ) -> Result<(CameraPoseEcef, SensorIntrinsics), BlockError> {
        if spec.airframe != AirframeVisibility::External {
            return spec.pose_and_intrinsics_on(body, vehicle, cg_body_m);
        }
        let followed = self.steadied(vehicle);
        let Some(tracker) = spec.flyby_tracker(body, vehicle) else {
            return spec.pose_and_intrinsics_on(body, &followed, cg_body_m);
        };
        spec.validate_inputs(vehicle, cg_body_m)?;
        tracker.validate()?;
        let observer = self.observer(body, &tracker, vehicle);
        Ok(flyby_pose_from(
            body,
            observer,
            &tracker,
            &followed,
            &spec.base_intrinsics,
        ))
    }

    /// Where the flyby observer stands: unmoved until the vehicle has passed and receded,
    /// then half a cell ahead on the track of that moment.
    fn observer(
        &mut self,
        body: &BodyEllipsoid,
        tracker: &FlybyTracker,
        vehicle: &VehicleState,
    ) -> DVec3 {
        let reach_m = STATION_REACH
            * DVec3::new(
                0.5 * tracker.grid_step_m,
                tracker.lateral_offset_m,
                tracker.vertical_offset_m,
            )
            .length();
        if let Some(station) = self.station
            && station.tracker == *tracker
            && (vehicle.position_ecef - station.observer_ecef).length() <= reach_m
        {
            return station.observer_ecef;
        }
        let observer_ecef = flyby_station_ahead(body, tracker, vehicle);
        self.station = Some(Station {
            tracker: *tracker,
            observer_ecef,
        });
        observer_ecef
    }
}
