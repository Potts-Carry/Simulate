//! Aircraft that tell everybody in reach where they are.

use std::collections::BTreeMap;

use sim_geo::Geodetic;
use sim_rf::{Antenna, LinkBudget, RfScene};
use sim_spacetime::SimInstant;

use crate::TransponderError;
use crate::fade::{HOPELESS_DB, draw_db};

#[cfg(test)]
mod tests;

/// Fixes the fades, so every run of a flight repeats them.
const SEED: u64 = 0x5351_5454;

/// How an aircraft tells its position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Broadcast {
    /// ADS-B squitters on 1090 MHz from an airliner or a fast aircraft.
    SquitterLarge,
    /// ADS-B squitters on 1090 MHz from a light aircraft.
    SquitterLight,
    /// Remote identification of a small drone on 2.4 GHz, heard by a telephone or tablet.
    DroneIdentification,
}

impl Broadcast {
    /// The sender's strength and the ears of the set that listens for it.
    ///
    /// The powers of the squitters at the antenna are those of report ATC-42: 57 dBm less
    /// 3 dB of cable, and the 18.5 dBW a slow and low aircraft may do with. The receiver
    /// hears -79 dBm, a middling class of airborne set. No source gives the figures of the
    /// drones; theirs are 100 mW and an ordinary telephone. The width of either receiver and
    /// the lead over other transmitters are assumed.
    const fn budget(self) -> LinkBudget {
        let (frequency_hz, bandwidth_hz, radiated_dbm, weakest_dbm) = match self {
            Self::SquitterLarge => (1.090e9, 6.0e6, 54.0, -79.0),
            Self::SquitterLight => (1.090e9, 6.0e6, 48.5, -79.0),
            Self::DroneIdentification => (2.440e9, 2.0e6, 20.0, -95.0),
        };
        LinkBudget {
            frequency_hz,
            radiated_dbm,
            weakest_dbm,
            bandwidth_hz,
            lead_db: 10.0,
        }
    }

    /// Positions it sends in a second. The rules ask for one (14 CFR 91.227, 89.320), and
    /// airborne squitters usually come twice as often.
    const fn per_second(self) -> f64 {
        match self {
            Self::SquitterLarge | Self::SquitterLight => 2.0,
            Self::DroneIdentification => 1.0,
        }
    }
}

/// The receiver for the broadcasts of others.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BroadcastReceiver {
    /// Number of the last broadcast that came due, by address.
    due: BTreeMap<u32, i64>,
}

impl BroadcastReceiver {
    /// Whether a broadcast of the aircraft with `address`, now at `from`, has come in at
    /// `own` since the last call.
    ///
    /// One that came due and faded away gives `false`, and so does every call before the next
    /// is due.
    pub fn hears(
        &mut self,
        address: u32,
        sent: Broadcast,
        [from, own]: [&Geodetic; 2],
        at: SimInstant,
        scene: RfScene<'_>,
    ) -> Result<bool, TransponderError> {
        let seconds = at.as_seconds();
        // Nobody sends in step with anybody else.
        let start = (f64::from(address) * 0.618_033_988_75).fract();
        let number = libm::floor(start + seconds * sent.per_second()) as i64;
        if self.due.insert(address, number) == Some(number) {
            return Ok(false);
        }
        let ends = [from, own].map(|place| Antenna::Aloft(*place));
        let [there, here] = &ends;
        let margin_db = sent
            .budget()
            .margin_db(scene, there, here, HOPELESS_DB)
            .map_err(|source| TransponderError::Broadcast { address, source })?;
        // Both aircraft have an antenna to fade.
        let fade_db = draw_db(SEED, address, number) + draw_db(!SEED, address, number);
        Ok(margin_db + fade_db >= 0.0)
    }
}
