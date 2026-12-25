//! Transmitters on the air, and what they pour into receivers that listen for something
//! else.

use glam::DVec3;
use sim_geo::geodetic_to_ecef;

use crate::{Antenna, RfError, RfScene, free_space_loss_db, from_db, terrain_loss_db, to_db};

#[cfg(test)]
mod tests;

/// A wave this far below what a receiver could notice is not worth a look at the terrain,
/// dB. It would raise the noise by 0.04 dB.
const NEGLIGIBLE_DB: f64 = 20.0;

/// A stretch of the spectrum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    /// Its middle, hertz.
    pub center_hz: f64,
    /// Its width, hertz. A bare carrier has none.
    pub width_hz: f64,
}

impl Band {
    /// The share of this band's power that a receiver open to `other` lets in, from 0 to 1.
    /// The power is taken to be spread evenly.
    #[must_use]
    pub fn share_within(&self, other: &Self) -> f64 {
        let edges = |band: &Self| {
            let half = 0.5 * band.width_hz.max(0.0);
            (band.center_hz - half, band.center_hz + half)
        };
        let ((low, high), (from, to)) = (edges(self), edges(other));
        if self.width_hz <= 0.0 {
            return if low >= from && low <= to { 1.0 } else { 0.0 };
        }
        ((high.min(to) - low.max(from)) / self.width_hz).clamp(0.0, 1.0)
    }
}

/// A transmitter that sends the same in every direction, whoever hears it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emitter {
    /// Where it stands.
    pub antenna: Antenna,
    /// What it fills. A sweeping transmitter fills all that it sweeps over.
    pub band: Band,
    /// Mean power it radiates, as an isotropic antenna would have to be fed, dBm.
    pub radiated_dbm: f64,
}

/// A wave as it comes in at an isotropic antenna.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrival {
    /// The part of its power that lies in the receiver's band, dBm.
    pub power_dbm: f64,
    /// Unit vector from the antenna to the transmitter, Earth-fixed.
    pub toward: DVec3,
    /// What the transmitter fills.
    pub band: Band,
}

impl RfScene<'_> {
    /// Every wave from the scene's [`emitters`](Self::emitters) that comes in at `antenna`
    /// within `band` and might matter to a receiver that notices `faintest_dbm`.
    pub fn arrivals(
        &self,
        antenna: &Antenna,
        band: &Band,
        faintest_dbm: f64,
    ) -> Result<Vec<Arrival>, RfError> {
        let mut arrivals = Vec::new();
        let here = geodetic_to_ecef(&antenna.position());
        for emitter in self.emitters {
            let share = emitter.band.share_within(band);
            if share <= 0.0 {
                continue;
            }
            let frequency_hz = emitter.band.center_hz;
            let empty_dbm = emitter.radiated_dbm + to_db(share)
                - free_space_loss_db(emitter.antenna.distance_m(antenna), frequency_hz);
            if empty_dbm < faintest_dbm - NEGLIGIBLE_DB {
                continue;
            }
            let ground_db = terrain_loss_db(*self, &emitter.antenna, antenna, frequency_hz)?;
            let away = geodetic_to_ecef(&emitter.antenna.position()) - here;
            arrivals.push(Arrival {
                power_dbm: empty_dbm - ground_db,
                toward: away.normalize_or_zero(),
                band: emitter.band,
            });
        }
        Ok(arrivals)
    }

    /// Power of all of them together, milliwatts, after an antenna whose gain toward a unit
    /// vector is `gain_db`, in dB over an isotropic one, and never more than `peak_db`.
    pub fn interference_mw(
        &self,
        antenna: &Antenna,
        band: &Band,
        faintest_dbm: f64,
        peak_db: f64,
        gain_db: impl Fn(DVec3) -> f64,
    ) -> Result<f64, RfError> {
        let arrivals = self.arrivals(antenna, band, faintest_dbm - peak_db)?;
        let heard = |wave: &Arrival| from_db(wave.power_dbm + gain_db(wave.toward));
        Ok(arrivals.iter().map(heard).sum())
    }
}
