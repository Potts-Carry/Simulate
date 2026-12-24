//! A transmitter's place, and where the aircraft stands from it.

use glam::DVec3;
use sim_geo::{Geodetic, LocalFrame, geodetic_to_ecef};

use crate::Listener;

/// Where an antenna stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Site {
    /// Latitude and longitude; the height is zero.
    pub(crate) position: Geodetic,
    /// The same point, Earth-fixed.
    pub(crate) origin: DVec3,
    pub(crate) local: LocalFrame,
    /// Charted height above mean sea level, metres.
    pub(crate) elevation_m: f64,
}

/// The aircraft as seen from a [`Site`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sight {
    /// Metres north of the site.
    pub(crate) north_m: f64,
    /// Metres east of the site.
    pub(crate) east_m: f64,
    /// Metres above the site.
    pub(crate) up_m: f64,
}

impl Site {
    pub(crate) fn new(lat_deg: f64, lon_deg: f64, elevation_m: f64) -> Self {
        let position = Geodetic::from_degrees(lat_deg, lon_deg, 0.0);
        Self {
            position,
            origin: geodetic_to_ecef(&position),
            local: LocalFrame::at(&position),
            elevation_m,
        }
    }

    pub(crate) fn sight(&self, listener: &Listener) -> Sight {
        let p = self
            .local
            .ecef_to_ned_vector(listener.surface() - self.origin);
        Sight {
            north_m: p.x,
            east_m: p.y,
            up_m: listener.msl_m() - self.elevation_m,
        }
    }

    /// The antenna itself, `mast_m` over the ground, above the ellipsoid.
    pub(crate) fn mast(&self, mast_m: f64, geoid_m: f64) -> Geodetic {
        Geodetic {
            height_m: self.elevation_m + geoid_m + mast_m,
            ..self.position
        }
    }
}

impl Sight {
    /// Distance over the ground, metres.
    pub(crate) fn ground_m(&self) -> f64 {
        libm::hypot(self.north_m, self.east_m)
    }

    /// Straight-line distance, metres.
    pub(crate) fn slant_m(&self) -> f64 {
        libm::hypot(self.ground_m(), self.up_m)
    }

    /// True bearing of the aircraft from the site, radians.
    pub(crate) fn bearing_rad(&self) -> f64 {
        libm::atan2(self.east_m, self.north_m)
    }

    /// Metres ahead of and right of the site, for one looking along `course_rad`.
    pub(crate) fn along(&self, course_rad: f64) -> (f64, f64) {
        let (sin, cos) = (libm::sin(course_rad), libm::cos(course_rad));
        (
            self.north_m * cos + self.east_m * sin,
            self.east_m * cos - self.north_m * sin,
        )
    }
}
