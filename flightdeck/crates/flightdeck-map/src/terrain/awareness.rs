//! When terrain near the aircraft's height is drawn as a caution or a warning.
//!
//! Every view that colours terrain reads the limits here, so one mountain has the same colour on
//! each of them.

/// Terrain this far below the aircraft, or higher, is a warning: 100 ft.
pub const WARNING_BELOW_M: f64 = 30.48;
/// Terrain this far below the aircraft, or higher, is a caution: 1,000 ft, as terrain displays in
/// aeroplanes have it.
pub const CAUTION_BELOW_M: f64 = 304.8;
/// Below this height above ground, 150 ft, the ground the aircraft uses is not a hazard.
pub const GROUND_INHIBIT_AGL_M: f64 = 45.72;
/// Near the ground, what rises this far above the aircraft, 200 ft, is still a caution.
pub const GROUND_CAUTION_ABOVE_M: f64 = 60.96;
/// Near the ground, what rises this far above the aircraft is still a warning.
pub const GROUND_WARNING_ABOVE_M: f64 = 150.0;

/// What terrain at some elevation means to the aircraft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainHazard {
    /// Well below.
    Clear,
    /// Close below.
    Caution,
    /// At the aircraft's height, or nearly.
    Warning,
}

/// The elevations from which terrain is a hazard to an aircraft at some height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HazardElevations {
    /// Where the caution starts, in metres.
    pub caution_m: f64,
    /// Where the warning starts, in metres.
    pub warning_m: f64,
}

impl HazardElevations {
    /// The limits for an aircraft at `altitude_m`.
    #[must_use]
    pub fn at(altitude_m: f64, is_ground_inhibited: bool) -> Self {
        if is_ground_inhibited {
            Self {
                caution_m: altitude_m + GROUND_CAUTION_ABOVE_M,
                warning_m: altitude_m + GROUND_WARNING_ABOVE_M,
            }
        } else {
            Self {
                caution_m: altitude_m - CAUTION_BELOW_M,
                warning_m: altitude_m - WARNING_BELOW_M,
            }
        }
    }

    /// What terrain at `elevation_m` is.
    #[must_use]
    pub fn hazard(&self, elevation_m: f64) -> TerrainHazard {
        if elevation_m >= self.warning_m {
            TerrainHazard::Warning
        } else if elevation_m >= self.caution_m {
            TerrainHazard::Caution
        } else {
            TerrainHazard::Clear
        }
    }
}

/// Whether the aircraft is so low over the ground that the ground itself is not coloured as a
/// hazard. An unknown ground elevation never hides one.
#[must_use]
pub fn is_ground_inhibited(altitude_m: f64, ground_elevation_m: Option<f64>) -> bool {
    altitude_m.is_finite()
        && ground_elevation_m
            .is_some_and(|ground| ground.is_finite() && altitude_m - ground < GROUND_INHIBIT_AGL_M)
}

#[cfg(test)]
mod tests;
