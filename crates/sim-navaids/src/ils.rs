//! The localizer and glide slope of an instrument landing system.
//!
//! Both are differences in depth of modulation (DDM) between two tones, one stronger on
//! each side of the beam. ICAO Annex 10, volume I, 3.1 fixes the widths used here.

use core::f64::consts::{FRAC_PI_2, PI};

use crate::station::{Sight, Site};

#[cfg(test)]
mod tests;

/// DDM that drives the localizer needle to the end of its scale.
pub const LOCALIZER_FULL_SCALE_DDM: f64 = 0.155;
/// DDM that drives the glide slope needle to the end of its scale.
pub const GLIDE_FULL_SCALE_DDM: f64 = 0.175;

/// Antenna height of a localizer over the ground, metres. Assumed.
pub(crate) const LOCALIZER_MAST_M: f64 = 3.0;
/// Upper antenna of a glide slope mast that lays its beam at three degrees, metres.
pub(crate) const GLIDE_MAST_M: f64 = 8.6;
/// Middle of the glide slope band, which is under 6 MHz wide, hertz.
pub(crate) const GLIDE_HZ: f64 = 332.0e6;
/// Power a localizer radiates along its course, dBm; ICAO Doc 9718, volume II.
pub(crate) const LOCALIZER_DBM: f64 = 57.0;
/// Power a glide slope radiates along its path, dBm; ICAO Doc 9718, volume II.
pub(crate) const GLIDE_DBM: f64 = 50.0;

/// DDM a localizer rises to beside its course and holds from there out.
const CLEARANCE_DDM: f64 = 0.18;
/// Localizer power against the course, dB, by degrees off it: what puts the least field
/// ICAO asks for at 25 NM within 10 degrees, 17 NM at 35 degrees and 10 NM outside.
const LOCALIZER_PATTERN_DB: [(f64, f64); 4] =
    [(0.0, 0.0), (10.0, 0.0), (35.0, -3.35), (90.0, -7.96)];
/// Half-power width of the glide slope's beam in azimuth, degrees, which covers the 8
/// degrees either side that ICAO asks for. Assumed.
const GLIDE_BEAM_DEG: f64 = 24.0;
/// DDM is this times the cosine below, so that it reaches 0.0875 at 0.12 of the path angle
/// from the path.
const GLIDE_SLOPE_DDM: f64 = 0.467;

/// A localizer and what is paired with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Localizer {
    /// Published inbound course, degrees magnetic.
    pub(crate) magnetic_course_deg: f64,
    /// The same course, radians true.
    pub(crate) true_course_rad: f64,
    /// Angle off course that fills the scale.
    pub(crate) half_width_rad: f64,
    /// Whether the antenna shines backward too, along the course's extension.
    pub(crate) back_course: bool,
    pub(crate) glide: Option<Glide>,
}

/// A glide slope.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Glide {
    pub(crate) site: Site,
    pub(crate) angle_rad: f64,
}

/// A beam as it is in one place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Beam {
    /// Difference in depth of modulation, positive toward the needle's right or up.
    pub(crate) ddm: f64,
    /// Radiated power toward the place against the peak, dB.
    pub(crate) pattern_db: f64,
}

impl Localizer {
    /// Whether the aircraft in `sight` is on the front course's side of the antenna.
    pub(crate) fn faces(&self, sight: &Sight) -> bool {
        sight.along(self.true_course_rad + PI).0 > 0.0
    }

    /// The beam at an aircraft in `sight` of the localizer, or `None` behind an antenna that
    /// has no back course: today's arrays put out next to nothing there.
    ///
    /// Behind the antenna each tone stays on its side of the line. An aircraft that flies in
    /// there has turned round, so to its crew the needle points the wrong way. The back course
    /// is assumed to be as strong and as wide as the front one.
    pub(crate) fn beam(&self, sight: &Sight) -> Option<Beam> {
        let (ahead, right) = sight.along(self.true_course_rad + PI);
        if !self.back_course && !self.faces(sight) {
            return None;
        }
        // Facing the aircraft, its left is the course's right.
        let off_rad = libm::atan2(right, ahead.abs());
        let ddm = off_rad / self.half_width_rad * LOCALIZER_FULL_SCALE_DDM;
        let level = (sight.ground_m() / sight.slant_m().max(1.0)).max(1.0e-3);
        Some(Beam {
            ddm: ddm.clamp(-CLEARANCE_DDM, CLEARANCE_DDM),
            pattern_db: interpolated(off_rad.to_degrees().abs()) + 20.0 * libm::log10(level),
        })
    }
}

fn interpolated(off_deg: f64) -> f64 {
    LOCALIZER_PATTERN_DB
        .windows(2)
        .find_map(|pair| match pair {
            [(near, high), (far, low)] if off_deg <= *far => {
                Some(high + (low - high) * (off_deg - near) / (far - near))
            }
            _ => None,
        })
        .unwrap_or(f64::NEG_INFINITY)
}

impl Glide {
    /// The beam at an aircraft in `sight` of the glide slope mast, for landings along
    /// `course_rad`.
    ///
    /// Two antennas, one twice as high as the other, stand over ground that mirrors them.
    /// The lower one's carrier is strongest on the path and vanishes at twice its angle; the
    /// upper one's sidebands vanish on the path, and again at three times its angle. There
    /// the needle centres too, and moves the wrong way.
    pub(crate) fn beam(&self, sight: &Sight, course_rad: f64) -> Option<Beam> {
        let (ahead, right) = sight.along(course_rad + PI);
        if ahead <= 0.0 || sight.up_m <= 0.0 {
            return None;
        }
        let rise = sight.up_m / sight.slant_m();
        let phase = FRAC_PI_2 * rise / libm::sin(self.angle_rad);
        let across = libm::atan2(right, ahead).to_degrees() / GLIDE_BEAM_DEG;
        let carrier = libm::sin(phase).abs().max(1.0e-6);
        Some(Beam {
            ddm: GLIDE_SLOPE_DDM * libm::cos(phase),
            pattern_db: 20.0 * libm::log10(carrier) - 12.0 * across * across,
        })
    }
}
