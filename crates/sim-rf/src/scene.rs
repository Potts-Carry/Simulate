//! The world around an antenna.

use sim_atmosphere::{AtmosphereField, AtmosphereSample};
use sim_geo::{Geodetic, UtcTime};

use crate::surface::{RadarSurface, SurfaceKind, SurfacePatch, sea_state_from_wind};
use crate::{Emitter, RfError};

/// Height the wind that raises the sea is read at, metres above the water.
const SEA_WIND_HEIGHT_M: f64 = 10.0;

/// The world around an antenna while it looks one way.
#[derive(Clone, Copy)]
pub struct RfScene<'a> {
    /// The air, with the rain it carries.
    pub air: &'a dyn AtmosphereField,
    /// The ground below.
    pub surface: &'a dyn RadarSurface,
    /// The transmitters that a receiver may pick up without having asked for them.
    pub emitters: &'a [Emitter],
    /// Time the air is read at.
    pub utc: UtcTime,
}

impl RfScene<'_> {
    /// The air at `position`, which lies `range_m` down the beam.
    pub fn air_at(&self, range_m: f64, position: &Geodetic) -> Result<AtmosphereSample, RfError> {
        self.air
            .sample(position, self.utc)
            .map_err(|source| RfError::Air {
                range_m,
                height_m: position.height_m,
                source,
            })
    }

    /// The ground under `position`, which lies `range_m` down the beam.
    pub fn ground_at(
        &self,
        range_m: f64,
        position: &Geodetic,
    ) -> Result<Option<SurfacePatch>, RfError> {
        self.surface
            .patch(position)
            .map_err(|source| RfError::Surface { range_m, source })
    }

    /// Douglas sea state of `patch` at `position`, as the wind over it raises
    /// it; zero on land.
    pub fn sea_state_at(
        &self,
        range_m: f64,
        position: &Geodetic,
        patch: &SurfacePatch,
    ) -> Result<f64, RfError> {
        if patch.kind == SurfaceKind::Land {
            return Ok(0.0);
        }
        let over_water = Geodetic {
            height_m: patch.height_m + SEA_WIND_HEIGHT_M,
            ..*position
        };
        let wind = self.air_at(range_m, &over_water)?.wind_ned_m_s;
        Ok(sea_state_from_wind(libm::hypot(wind.x, wind.y)))
    }
}
