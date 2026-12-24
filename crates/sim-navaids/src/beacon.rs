//! DME, the direction finder and marker beacons.

use sim_geo::geodetic_to_ecef;

use crate::Listener;
use crate::catalog;
use crate::paths::{Transmitter, Wave};
use crate::station::Site;

mod adf;
mod marker;
#[cfg(test)]
mod tests;

pub use adf::{AdfReading, direction, seek_ndb};
pub use marker::{MarkerLamps, MarkerSensitivity, lamps};

pub(crate) use adf::Ndb;
pub(crate) use marker::{Marker, MarkerKind};

/// Weakest reply an interrogator tracks, at an isotropic antenna, dBm: -120 dBW and the 9 dB
/// of line loss that ICAO Doc 9718, volume II, plans with.
pub(crate) const DME_FLAG_DBM: f64 = -81.0;
/// Antenna height of a transponder over the ground, metres. Assumed.
const DME_MAST_M: f64 = 10.0;

/// A distance measuring transponder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Dme {
    pub(crate) site: Site,
    /// VHF channel it is paired with.
    pub(crate) khz: u32,
    pub(crate) ident: [u8; 4],
    /// Radius of its service volume, nautical miles.
    pub(crate) reach_nm: f64,
}

/// What a distance measuring set has measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DmeReading {
    /// Zero-padded ASCII identifier of the station.
    pub ident: [u8; 4],
    /// Distance as the pulse flies, metres. Straight overhead it reads the height.
    pub slant_m: f64,
    /// Rate at which the distance shrinks, metres per second, which a set reads off
    /// successive replies and shows as ground speed.
    pub closing_m_s: f64,
}

/// The transponders paired with `khz`.
pub(crate) fn dmes_on(khz: u32) -> &'static [Dme] {
    catalog::on(&catalog::beacons().dmes, khz, |dme| dme.khz)
}

impl Dme {
    /// Power radiated, dBm: ICAO's typical figures for landing, terminal and en-route
    /// transponders.
    pub(crate) fn radiated_dbm(&self) -> f64 {
        30.0 + match self.reach_nm {
            reach if reach <= 25.0 => 27.0,
            reach if reach <= 100.0 => 30.0,
            _ => 37.0,
        }
    }

    pub(crate) fn transmitter(&self) -> Transmitter {
        Transmitter {
            site: self.site,
            khz: self.khz,
            ident: self.ident,
            wave: Wave::Distance,
            frequency_hz: reply_hz(self.khz),
            mast_m: DME_MAST_M,
        }
    }

    pub(crate) fn reading(&self, listener: &Listener) -> DmeReading {
        let antenna = geodetic_to_ecef(&self.site.mast(DME_MAST_M, listener.geoid_m));
        let to_station = antenna - geodetic_to_ecef(&listener.position);
        DmeReading {
            ident: self.ident,
            slant_m: to_station.length(),
            closing_m_s: listener
                .velocity_ecef_m_s
                .dot(to_station.normalize_or_zero()),
        }
    }
}

/// Frequency of the replies on the channel paired with `khz`, hertz.
pub(crate) fn reply_hz(khz: u32) -> f64 {
    let tenths = khz / 100;
    let number = if tenths < 1_123 {
        tenths.saturating_sub(1_080) + 17
    } else {
        tenths - 1_123 + 70
    };
    // X channels answer below their number's middle and above it, Y channels between.
    let x_channel = khz.is_multiple_of(100);
    let base_mhz = if x_channel == (number <= 63) {
        961
    } else {
        1_087
    };
    f64::from(base_mhz + number) * 1.0e6
}
