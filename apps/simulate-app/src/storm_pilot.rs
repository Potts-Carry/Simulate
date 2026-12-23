//! A pilot for storm penetrations: holds a ground track through a moving eye, a true
//! height, and an equivalent airspeed on any fixed-wing aircraft the app can fly.
//!
//! Steering by ground track rather than heading lets the aircraft find its own crab angle, as
//! reconnaissance crews do in the eyewall, where the crosswind can exceed 100 kt.

use glam::DVec3;
use sim_core::{ControlInputs, VehicleState};
use sim_geo::{LocalFrame, ecef_to_geodetic};

use crate::flight::Flight;

/// Steepest bank the pilot asks for, radians. Crews keep turns shallow in heavy turbulence.
const BANK_LIMIT_RAD: f64 = 0.35;
/// Fastest climb or descent used to regain altitude, m/s.
const CLIMB_LIMIT_M_S: f64 = 6.0;
/// Distance over which a cross-track error is flown off, metres.
const INTERCEPT_M: f64 = 4_000.0;

/// What the pilot reads each step, resolved into local level axes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Attitude {
    track_rad: f64,
    climb_m_s: f64,
    pitch_rad: f64,
    bank_rad: f64,
}

impl Attitude {
    fn of(state: &VehicleState) -> Self {
        let local = LocalFrame::at(&ecef_to_geodetic(state.position_ecef));
        let velocity = state.velocity_ecef;
        let nose = state.attitude * DVec3::X;
        let right = state.attitude * DVec3::Y;
        let belly = state.attitude * DVec3::Z;
        Self {
            track_rad: velocity
                .dot(local.east())
                .atan2(velocity.dot(local.north())),
            climb_m_s: velocity.dot(local.up()),
            pitch_rad: nose.dot(local.up()).clamp(-1.0, 1.0).asin(),
            bank_rad: (-right.dot(local.up())).atan2(-belly.dot(local.up())),
        }
    }
}

/// Holds one straight penetration leg through the eye.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StormPilot {
    course_rad: f64,
    altitude_m: f64,
    airspeed_m_s: f64,
    throttle: f64,
    pitch_trim_rad: f64,
    stick_trim: f64,
}

impl StormPilot {
    /// A pilot flying `course_rad` through the eye at `altitude_m` above the ellipsoid and
    /// `airspeed_m_s` equivalent airspeed.
    #[must_use]
    pub const fn new(course_rad: f64, altitude_m: f64, airspeed_m_s: f64) -> Self {
        Self {
            course_rad,
            altitude_m,
            airspeed_m_s,
            throttle: 0.6,
            pitch_trim_rad: 0.03,
            stick_trim: 0.0,
        }
    }

    /// Control positions for the next `dt_s` seconds of `flight`.
    pub fn steer(&mut self, flight: &Flight, dt_s: f64) -> ControlInputs {
        let state = flight.vehicle_state();
        let now = Attitude::of(&state);
        let height_m = ecef_to_geodetic(state.position_ecef).height_m;
        let air = flight.steady_air();
        let rate = state.angular_rate_body;

        let wanted_climb =
            (0.08 * (self.altitude_m - height_m)).clamp(-CLIMB_LIMIT_M_S, CLIMB_LIMIT_M_S);
        let climb_error = wanted_climb - now.climb_m_s;
        self.pitch_trim_rad =
            (self.pitch_trim_rad + 0.0012 * climb_error * dt_s).clamp(-0.12, 0.20);
        let pitch = (self.pitch_trim_rad + 0.007 * climb_error).clamp(-0.17, 0.24);
        let pitch_error = pitch - now.pitch_rad;
        self.stick_trim = (self.stick_trim + 0.5 * pitch_error * dt_s).clamp(-0.5, 0.5);

        let track_error = wrap_pi(self.wanted_track(flight) - now.track_rad);
        let bank = (1.1 * track_error).clamp(-BANK_LIMIT_RAD, BANK_LIMIT_RAD);

        let speed_error = self.airspeed_m_s - air.equivalent_airspeed_m_s();
        self.throttle = (self.throttle + 0.006 * speed_error * dt_s).clamp(0.12, 1.0);

        ControlInputs {
            roll: 1.6 * (bank - now.bank_rad) - 0.7 * rate.x,
            pitch: self.stick_trim + 2.2 * pitch_error - 1.1 * rate.y,
            yaw: -0.8 * rate.z,
            throttle: self.throttle + 0.03 * speed_error,
        }
        .clamped()
    }

    /// Track that flies off the cross-track error to the line through the eye.
    fn wanted_track(&self, flight: &Flight) -> f64 {
        let Some((north, east)) = flight.cyclone_offset_ne_m() else {
            return self.course_rad;
        };
        let (sin_c, cos_c) = self.course_rad.sin_cos();
        let right_of_line_m = east * cos_c - north * sin_c;
        self.course_rad - (right_of_line_m / INTERCEPT_M).atan().clamp(-0.6, 0.6)
    }
}

fn wrap_pi(angle: f64) -> f64 {
    let (s, c) = angle.sin_cos();
    s.atan2(c)
}

#[cfg(test)]
mod tests;
