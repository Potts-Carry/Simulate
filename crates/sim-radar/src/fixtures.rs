//! Worlds simple enough to work out the echo by hand.

use core::cell::Cell;

use glam::DVec3;
use sim_atmosphere::{
    AtmosphereError, AtmosphereField, AtmosphereSample, PrecipitationKind, StandardAtmosphere,
};
use sim_geo::{Geodetic, UtcTime, geodetic_to_ecef};
use sim_scenery::SceneryError;

use sim_rf::{Antenna, Band, Emitter, GroundTrack, RadarSurface, SurfaceKind, SurfacePatch};

/// Metres over the ground from [`home`] to `position`: the straight line
/// between the two points at height zero, a few metres short at 100 km.
pub(crate) fn from_home_m(position: &Geodetic) -> f64 {
    let low = |p: &Geodetic| {
        geodetic_to_ecef(&Geodetic {
            height_m: 0.0,
            ..*p
        })
    };
    low(position).distance(low(&home(0.0)))
}

/// Where the test antennas hang.
pub(crate) fn home(height_m: f64) -> Geodetic {
    Geodetic::from_degrees(26.0, -76.0, height_m)
}

pub(crate) fn utc() -> UtcTime {
    UtcTime::from_unix_seconds(1_441_000_000.0)
}

/// Warm air with rain falling at the rate, mm/h, that `rate` gives for a place.
pub(crate) struct Rain<F>(pub(crate) F);

/// Wind over every test sea, m/s.
pub(crate) const WIND_M_S: f64 = 10.0;

impl<F: Fn(&Geodetic) -> f64> AtmosphereField for Rain<F> {
    fn sample(
        &self,
        position: &Geodetic,
        utc: UtcTime,
    ) -> Result<AtmosphereSample, AtmosphereError> {
        let mut air = StandardAtmosphere.sample(&home(0.0), utc)?;
        air.temperature_k = 290.0;
        air.wind_ned_m_s = DVec3::new(0.0, WIND_M_S, 0.0);
        air.weather.precip_rate_mm_h = (self.0)(position);
        air.weather.precip_kind = PrecipitationKind::Rain;
        Ok(air)
    }
}

pub(crate) fn dry() -> impl AtmosphereField {
    Rain(|_: &Geodetic| 0.0)
}

/// Land whose height follows the distance from [`home`].
pub(crate) struct Hills<F>(pub(crate) F);

impl<F: Fn(f64) -> f64> RadarSurface for Hills<F> {
    fn patch(&self, position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(Some(SurfacePatch {
            height_m: (self.0)(from_home_m(position)),
            kind: SurfaceKind::Land,
        }))
    }
}

/// Ground nobody has data for.
pub(crate) struct Unmapped;

impl RadarSurface for Unmapped {
    fn patch(&self, _position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(None)
    }
}

/// Unmapped ground whose store fails once `reads` patches have been read.
pub(crate) struct Broken {
    pub(crate) reads: Cell<u32>,
}

impl RadarSurface for Broken {
    fn patch(&self, _position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        let left = self.reads.get();
        if left == 0 {
            return Err(SceneryError::Deferred {
                capability: "ground past the last patch",
            });
        }
        self.reads.set(left - 1);
        Ok(None)
    }
}

/// A transmitter on a mast 50 km east of [`home`] that fills 20 MHz about `frequency_hz`.
pub(crate) fn in_the_east(frequency_hz: f64, radiated_dbm: f64) -> Emitter {
    let track = GroundTrack::from_bearing(&home(0.0), core::f64::consts::FRAC_PI_2);
    Emitter {
        antenna: Antenna::Mast {
            foot: track.point(50.0e3, 0.0),
            height_m: 30.0,
        },
        band: Band {
            center_hz: frequency_hz,
            width_hz: 20.0e6,
        },
        radiated_dbm,
    }
}
