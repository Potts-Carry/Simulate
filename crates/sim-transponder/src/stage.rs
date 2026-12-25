//! Simple worlds, and aircraft placed about real radars in them.

use sim_atmosphere::StandardAtmosphere;
use sim_geo::{Geodetic, LocalFrame, UtcTime, ecef_to_geodetic, geodetic_to_ecef};
use sim_rf::{RadarSurface, RfScene, SurfaceKind, SurfacePatch};
use sim_scenery::SceneryError;
use sim_spacetime::{SimInstant, TICKS_PER_SECOND};

use crate::radar::{Radar, radars};

/// Sea-level land, but for a ridge that stands on it from `near` to `far` metres from a point.
pub(crate) struct Land(pub(crate) Option<(Geodetic, [f64; 2], f64)>);

fn low(place: &Geodetic) -> glam::DVec3 {
    geodetic_to_ecef(&Geodetic {
        height_m: 0.0,
        ..*place
    })
}

impl RadarSurface for Land {
    fn patch(&self, position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        let ridge = self.0.as_ref().filter(|(about, [near, far], _)| {
            (*near..*far).contains(&low(about).distance(low(position)))
        });
        Ok(Some(SurfacePatch {
            height_m: ridge.map_or(0.0, |(_, _, top_m)| *top_m),
            kind: SurfaceKind::Land,
        }))
    }
}

pub(crate) fn scene(land: &Land) -> RfScene<'_> {
    RfScene {
        air: &StandardAtmosphere,
        surface: land,
        emitters: &[],
        utc: UtcTime::from_unix_seconds(1_780_000_000.0),
    }
}

pub(crate) fn radar(ident: [u8; 4]) -> &'static Radar {
    radars().iter().find(|radar| radar.ident == ident).unwrap()
}

/// `north` and `east` metres of `from`, `height_m` over the ellipsoid.
pub(crate) fn beside(from: &Geodetic, [north, east]: [f64; 2], height_m: f64) -> Geodetic {
    let local = LocalFrame::at(from);
    let place = low(from) + local.north() * north + local.east() * east;
    Geodetic {
        height_m,
        ..ecef_to_geodetic(place)
    }
}

/// `milliseconds` into the flight.
pub(crate) fn after(milliseconds: u64) -> SimInstant {
    let ticks = u128::from(milliseconds) * u128::from(TICKS_PER_SECOND) / 1_000;
    SimInstant::from_ticks_u128(ticks)
}
