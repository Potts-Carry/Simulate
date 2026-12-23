//! The aircraft a radar flies on.

use glam::{DQuat, DVec3, EulerRot};
use sim_geo::Geodetic;
use sim_rf::GroundTrack;
use sim_spacetime::SimInstant;

use crate::RadarError;

#[cfg(test)]
mod tests;

/// The aircraft carrying the antenna.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarPlatform {
    /// When the state below holds.
    pub at: SimInstant,
    /// Antenna position; height above the reference ellipsoid.
    pub position: Geodetic,
    /// Velocity over the ground, north-east-down, m/s.
    pub velocity_ned_m_s: DVec3,
    /// True heading, radians.
    pub heading_rad: f64,
    /// Pitch, nose up positive, radians.
    pub pitch_rad: f64,
    /// Roll, right wing down positive, radians.
    pub roll_rad: f64,
}

impl RadarPlatform {
    pub(crate) fn require_finite(&self) -> Result<(), RadarError> {
        for (field, value) in [
            ("latitude", self.position.lat_rad),
            ("longitude", self.position.lon_rad),
            ("height", self.position.height_m),
            ("velocity", self.velocity_ned_m_s.length_squared()),
            ("heading", self.heading_rad),
            ("pitch", self.pitch_rad),
            ("roll", self.roll_rad),
        ] {
            if !value.is_finite() {
                return Err(RadarError::NonFinitePlatform { field });
            }
        }
        Ok(())
    }

    /// Where the antenna was `ago_s` before this state, on a straight path.
    pub(crate) fn position_before(&self, ago_s: f64) -> Geodetic {
        let v = self.velocity_ned_m_s;
        let height_m = self.position.height_m + v.z * ago_s;
        let track = GroundTrack::from_bearing(&self.position, libm::atan2(v.y, v.x));
        track.point(-libm::hypot(v.x, v.y) * ago_s, height_m)
    }

    /// `body` (forward, right, down) turned into north, east, down.
    pub(crate) fn ned(&self, body: DVec3) -> DVec3 {
        let turn = DQuat::from_euler(
            EulerRot::ZYX,
            self.heading_rad,
            self.pitch_rad,
            self.roll_rad,
        );
        turn * body
    }
}
