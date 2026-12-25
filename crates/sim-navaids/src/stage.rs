//! Simple worlds, and aircraft placed about real stations in them.

use glam::DVec3;
use sim_atmosphere::{AtmosphereError, AtmosphereField, AtmosphereSample, StandardAtmosphere};
use sim_geo::{Geodetic, UtcTime, ecef_to_geodetic, geodetic_to_ecef};
use sim_rf::{RadarSurface, RfScene, SurfaceKind, SurfacePatch};
use sim_scenery::SceneryError;
use sim_spacetime::{SimInstant, TICKS_PER_SECOND};

use crate::Listener;
use crate::station::Site;

pub(crate) const NM: f64 = 1_852.0;

/// Air moving `(north, east)` metres per second everywhere.
pub(crate) struct Wind(pub(crate) f64, pub(crate) f64);

impl AtmosphereField for Wind {
    fn sample(
        &self,
        position: &Geodetic,
        utc: UtcTime,
    ) -> Result<AtmosphereSample, AtmosphereError> {
        let mut air = StandardAtmosphere.sample(position, utc)?;
        air.wind_ned_m_s = DVec3::new(self.0, self.1, 0.0);
        Ok(air)
    }
}

/// Land `height_m` high, but for a ridge standing on it from `near` to `far` metres from a
/// site.
pub(crate) struct Land {
    pub(crate) height_m: f64,
    pub(crate) ridge: Option<(Geodetic, [f64; 2], f64)>,
}

impl RadarSurface for Land {
    fn patch(&self, position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        let low = |p: &Geodetic| {
            geodetic_to_ecef(&Geodetic {
                height_m: 0.0,
                ..*p
            })
        };
        let on_ridge = self.ridge.as_ref().filter(|(about, [near, far], _)| {
            (*near..*far).contains(&low(about).distance(low(position)))
        });
        Ok(Some(SurfacePatch {
            height_m: on_ridge.map_or(self.height_m, |(_, _, top_m)| *top_m),
            kind: SurfaceKind::Land,
        }))
    }
}

/// Flat land at `height_m`.
pub(crate) fn plain(height_m: f64) -> Land {
    Land {
        height_m,
        ridge: None,
    }
}

pub(crate) fn scene<'a>(air: &'a Wind, land: &'a Land) -> RfScene<'a> {
    RfScene {
        air,
        surface: land,
        emitters: &[],
        utc: UtcTime::from_unix_seconds(1_780_000_000.0),
    }
}

/// An aircraft `ahead` and `right` metres of `site` for one looking along `course_deg`, and
/// `up` metres above it, heading north with its wings level.
pub(crate) fn at(site: &Site, course_deg: f64, [ahead, right, up]: [f64; 3]) -> Listener {
    let (sin, cos) = course_deg.to_radians().sin_cos();
    let offset = site.local.north() * (cos * ahead - sin * right)
        + site.local.east() * (sin * ahead + cos * right);
    let place = ecef_to_geodetic(site.origin + offset);
    Listener {
        at: SimInstant::from_ticks_u128(u128::from(TICKS_PER_SECOND)),
        position: Geodetic {
            height_m: site.elevation_m + up,
            ..place
        },
        velocity_ecef_m_s: DVec3::ZERO,
        geoid_m: 0.0,
        heading_rad: 0.0,
        pitch_rad: 0.0,
        roll_rad: 0.0,
        runway: None,
    }
}
