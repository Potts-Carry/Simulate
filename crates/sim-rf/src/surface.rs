//! What the ground and the sea send back.

use sim_geo::Geodetic;
use sim_scenery::{SceneryError, WorldSurfaceQuery};

use crate::{from_db, to_db};

#[cfg(test)]
mod tests;

/// Highest ground, metres above mean sea level, taken for open water. A
/// height model holds no water mask, so land at or below sea level echoes as
/// sea.
const WATER_LEVEL_M: f64 = 0.5;
/// Grazing angles the sea model was fitted over, degrees.
const SEA_GRAZING_DEG: (f64, f64) = (0.1, 60.0);
/// Highest sea state the model was fitted over; rougher seas echo no more.
const SEA_STATE_MAX: f64 = 6.0;
/// Share of the power that flat sea water throws back at normal incidence, for
/// centimetre waves.
const WATER_REFLECTANCE: f64 = 0.61;
/// Echo of vegetated, rolling land per unit area at normal incidence, dB: the
/// `gamma` of a constant-gamma surface, assumed within the -10 to -20 dB that
/// textbooks give.
const LAND_GAMMA_DB: f64 = -15.0;

/// What the beam strikes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SurfaceKind {
    /// Open water, whose echo follows the wind.
    Water,
    /// Dry land.
    Land,
}

/// The ground at one point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfacePatch {
    /// Height above the reference ellipsoid, metres.
    pub height_m: f64,
    /// What lies there.
    pub kind: SurfaceKind,
}

impl SurfacePatch {
    /// Echo per unit area, dB, struck at `grazing_rad`. `sea_state` counts
    /// over water alone.
    #[must_use]
    pub fn backscatter_db(&self, frequency_hz: f64, grazing_rad: f64, sea_state: f64) -> f64 {
        match self.kind {
            SurfaceKind::Land => land_backscatter_db(grazing_rad),
            SurfaceKind::Water => sea_backscatter_db(frequency_hz, grazing_rad, sea_state),
        }
    }
}

/// The ground a radar looks down on.
pub trait RadarSurface {
    /// The ground under `position`, whose height is ignored. `Ok(None)` means
    /// the ground there is unknown: it returns no echo and shadows nothing but
    /// what the bare Earth hides.
    fn patch(&self, position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError>;
}

/// Water at ellipsoid height zero everywhere.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpenSea;

impl RadarSurface for OpenSea {
    fn patch(&self, _position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(Some(SurfacePatch {
            height_m: 0.0,
            kind: SurfaceKind::Water,
        }))
    }
}

/// The elevation data that physics stands on, as a radar target.
///
/// Those data follow the sea bed. Radio meets the water above it, so ground at or below sea
/// level counts as water with its face at sea level.
#[derive(Debug, Clone, Copy)]
pub struct SceneryTerrain<'a, Q: ?Sized>(pub &'a Q);

impl<Q: WorldSurfaceQuery + ?Sized> RadarSurface for SceneryTerrain<'_, Q> {
    fn patch(&self, position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        let heights = self.0.surface_heights(position)?;
        Ok(heights.map(|(ellipsoidal, orthometric)| {
            let (ground_m, msl_m) = (ellipsoidal.0, orthometric.0);
            if msl_m <= WATER_LEVEL_M {
                SurfacePatch {
                    height_m: ground_m - msl_m,
                    kind: SurfaceKind::Water,
                }
            } else {
                SurfacePatch {
                    height_m: ground_m,
                    kind: SurfaceKind::Land,
                }
            }
        }))
    }
}

/// Wind that raises sea state one, m/s, and the power by which more of it
/// raises the state.
const SEA_WIND: (f64, f64) = (3.16, 0.8);

/// Douglas sea state raised by a steady `wind_m_s`.
#[must_use]
pub fn sea_state_from_wind(wind_m_s: f64) -> f64 {
    let (first_m_s, power) = SEA_WIND;
    libm::pow(wind_m_s.max(0.0) / first_m_s, 1.0 / power).min(SEA_STATE_MAX)
}

/// Echo of the sea per unit area, dB, with horizontal polarisation.
///
/// Two parts add up. Ripples scatter at every angle, by the empirical model of
/// Gregers-Hansen and Mital (NRL/MR/5310--12-9346, 2012), fitted from 0.1 to 60
/// degrees of grazing and up to sea state 6; angles outside that span take the
/// value at its edge. Struck from nearly overhead, the wave facets that happen
/// to lie square to the beam mirror it back, by the slopes that Cox and Munk
/// (1954) measured from the glitter of the sun.
#[must_use]
pub fn sea_backscatter_db(frequency_hz: f64, grazing_rad: f64, sea_state: f64) -> f64 {
    let state = sea_state.clamp(0.0, SEA_STATE_MAX);
    to_db(from_db(ripple_db(frequency_hz, grazing_rad, state)) + glint(grazing_rad, state))
}

fn ripple_db(frequency_hz: f64, grazing_rad: f64, state: f64) -> f64 {
    let grazing_deg = grazing_rad
        .to_degrees()
        .clamp(SEA_GRAZING_DEG.0, SEA_GRAZING_DEG.1);
    let ghz = frequency_hz * 1.0e-9;
    -73.0
        + 20.781 * libm::log10(libm::sin(grazing_deg.to_radians()))
        + (27.5 + 7.351 * grazing_deg) * libm::log10(ghz) / (1.0 + 0.95 * grazing_deg)
        + 25.65
            * libm::pow(
                1.0 + state,
                1.0 / (2.0 + 0.085 * grazing_deg + 0.033 * state),
            )
        + 0.0054 * grazing_deg * grazing_deg
}

/// Echo per unit area of facets that face the beam, as a ratio.
fn glint(grazing_rad: f64, state: f64) -> f64 {
    let (first_m_s, power) = SEA_WIND;
    let wind_m_s = first_m_s * libm::pow(state, power);
    let slopes = 0.003 + 5.12e-3 * wind_m_s;
    let up = libm::sin(grazing_rad).max(1.0e-3).powi(2);
    let tilt = (1.0 - up).max(0.0) / up;
    WATER_REFLECTANCE / slopes / (up * up) * libm::exp(-tilt / slopes)
}

/// Echo of land per unit area, dB, growing with the sine of the grazing angle.
#[must_use]
pub fn land_backscatter_db(grazing_rad: f64) -> f64 {
    LAND_GAMMA_DB + 10.0 * libm::log10(libm::sin(grazing_rad).clamp(1.0e-4, 1.0))
}
