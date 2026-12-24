//! What the ground takes from each signal, worked out once per stretch of flight.

use std::collections::BTreeMap;

use sim_geo::Geodetic;
use sim_rf::{Antenna, RfScene, free_space_loss_db, terrain_loss_db};
use sim_spacetime::TICKS_PER_SECOND;

use crate::station::Site;
use crate::{Listener, NavaidError};

#[cfg(test)]
mod tests;

/// Side of the cells of latitude and longitude that share one loss, radians: 64 m or less.
const CELL_RAD: f64 = 1.0e-5;
/// Height of a cell, metres.
const CELL_HEIGHT_M: f64 = 5.0;
/// Seconds one loss serves an aircraft that stays in its cell, while terrain loads.
const CELL_SECONDS: u128 = 2;
/// Losses kept before the store starts afresh.
const MOST_KEPT: usize = 256;
/// Kilometres of horizon per root metre of height, on a 4/3-radius Earth.
const HORIZON_KM: f64 = 4.12;
/// Beyond the horizon by this much nothing is worth listening for, kilometres.
const TWILIGHT_KM: f64 = 100.0;

/// Which of a station's transmitters a loss belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Wave {
    /// The VOR or localizer.
    Course,
    /// The glide slope.
    Glide,
    /// The DME transponder.
    Distance,
}

/// One transmitter as the receiver's tables know it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Transmitter {
    pub(crate) site: Site,
    pub(crate) khz: u32,
    pub(crate) ident: [u8; 4],
    pub(crate) wave: Wave,
    pub(crate) frequency_hz: f64,
    /// Antenna height over the ground, metres.
    pub(crate) mast_m: f64,
}

/// Where and when a loss holds.
type Cell = [i64; 4];

/// The cell of `site` that the aircraft is in.
///
/// Every site counts cells from its own place. On a grid common to all, the losses of every
/// station on the channel would fall due in the one frame that crosses a line of it.
fn cell(site: &Site, listener: &Listener) -> Cell {
    let here = listener.position;
    let index = |away: f64, side: f64| libm::floor(away / side) as i64;
    let ticks = u128::from(TICKS_PER_SECOND);
    let place = (site.position.lat_rad / CELL_RAD).rem_euclid(1.0);
    let head_start = (place * (CELL_SECONDS * ticks) as f64) as u128;
    [
        index(here.lat_rad - site.position.lat_rad, CELL_RAD),
        index(here.lon_rad - site.position.lon_rad, CELL_RAD),
        index(here.height_m - site.elevation_m, CELL_HEIGHT_M),
        ((listener.at.ticks_u128() + head_start) / (CELL_SECONDS * ticks)) as i64,
    ]
}

/// Where in `cell` its loss is worked out.
fn middle(site: &Site, [lat, lon, height, _]: Cell) -> Geodetic {
    let middle = |index: i64| (index as f64 + 0.5) * CELL_RAD;
    Geodetic {
        lat_rad: site.position.lat_rad + middle(lat),
        lon_rad: site.position.lon_rad + middle(lon),
        // The top, so that an aircraft on its wheels is not put underground.
        height_m: site.elevation_m + (height as f64 + 1.0) * CELL_HEIGHT_M,
    }
}

/// Path losses kept from one listen to the next.
///
/// A loss is worked out for the middle of a cell of space and time, never for where the
/// aircraft happened to be when it entered, so it does not depend on the frames that came
/// before.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Paths {
    kept: BTreeMap<(u32, [u8; 4], Wave), (Cell, f64)>,
}

impl Paths {
    /// Power at an isotropic antenna on the aircraft from 0 dBm radiated toward it, dB, or
    /// `None` far beyond the horizon.
    pub(crate) fn gain_db(
        &mut self,
        from: &Transmitter,
        listener: &Listener,
        scene: RfScene<'_>,
    ) -> Result<Option<f64>, NavaidError> {
        let sight = from.site.sight(listener);
        let root = |height_m: f64| libm::sqrt(height_m.max(0.0));
        let horizon_km = HORIZON_KM * (root(from.mast_m) + root(listener.msl_m()));
        // Ground above sea level lifts the mast; the horizon only bounds the search.
        let lift_km = HORIZON_KM * root(from.site.elevation_m);
        if sight.ground_m() > 1_000.0 * (horizon_km + lift_km + TWILIGHT_KM) {
            return Ok(None);
        }
        let ground_db = self.ground_loss_db(from, listener, scene)?;
        Ok(Some(
            -free_space_loss_db(sight.slant_m(), from.frequency_hz) - ground_db,
        ))
    }

    fn ground_loss_db(
        &mut self,
        from: &Transmitter,
        listener: &Listener,
        scene: RfScene<'_>,
    ) -> Result<f64, NavaidError> {
        let cell = cell(&from.site, listener);
        let key = (from.khz, from.ident, from.wave);
        if let Some((_, loss_db)) = self.kept.get(&key).filter(|(kept, _)| *kept == cell) {
            return Ok(*loss_db);
        }
        let mast = Antenna::Mast {
            foot: from.site.mast(0.0, listener.geoid_m),
            height_m: from.mast_m,
        };
        let to = Antenna::Aloft(middle(&from.site, cell));
        let loss_db = terrain_loss_db(scene, &mast, &to, from.frequency_hz).map_err(|source| {
            NavaidError::Path {
                ident: String::from_utf8_lossy(&from.ident)
                    .trim_end_matches('\0')
                    .to_owned(),
                khz: from.khz,
                source,
            }
        })?;
        if self.kept.len() >= MOST_KEPT {
            self.kept.clear();
        }
        self.kept.insert(key, (cell, loss_db));
        Ok(loss_db)
    }
}
