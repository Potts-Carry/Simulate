//! The aircraft's antennas at one instant.

use glam::DVec3;
use sim_geo::{Geodetic, geodetic_to_ecef};
use sim_spacetime::SimInstant;

/// The runway end the tower is landing aircraft on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunwayInUse {
    /// Its landing threshold.
    pub threshold: Geodetic,
    /// Its true course, radians.
    pub true_course_rad: f64,
}

/// Where the aircraft's antennas are and how they lie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Listener {
    /// When the state below holds.
    pub at: SimInstant,
    /// Antenna position; height above the reference ellipsoid.
    pub position: Geodetic,
    /// Its velocity, Earth-fixed, metres per second.
    pub velocity_ecef_m_s: DVec3,
    /// Height of mean sea level above the ellipsoid here, metres. Stations are charted
    /// above mean sea level.
    pub geoid_m: f64,
    /// True heading, radians.
    pub heading_rad: f64,
    /// Pitch, nose up positive, radians.
    pub pitch_rad: f64,
    /// Roll, right wing down positive, radians.
    pub roll_rad: f64,
    /// The runway in use at the airport the aircraft is landing at.
    pub runway: Option<RunwayInUse>,
}

impl Listener {
    /// The point of the ellipsoid under the antennas, Earth-fixed.
    pub(crate) fn surface(&self) -> DVec3 {
        geodetic_to_ecef(&Geodetic {
            height_m: 0.0,
            ..self.position
        })
    }

    /// Height above mean sea level, metres.
    pub(crate) fn msl_m(&self) -> f64 {
        self.position.height_m - self.geoid_m
    }
}
