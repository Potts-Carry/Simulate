//! The beacon radars of airports, which question every transponder their beam sweeps over.

use std::sync::OnceLock;

use glam::DVec3;
use sim_geo::{Geodetic, LocalFrame, geodetic_to_ecef};
use sim_rf::LinkBudget;
use sim_spacetime::SimInstant;

#[cfg(test)]
mod tests;

/// `data/README.md` describes the file.
const RADARS: &[u8] = include_bytes!("../data/radars.bin");
const RADAR_BYTES: usize = 16;
/// Turns the antenna of an airport surveillance radar makes in a second: one in 4.8 s.
pub(crate) const TURNS_PER_S: f64 = 1.0 / 4.8;
/// Height of its antenna over the ground, metres. Assumed; no list gives it.
pub(crate) const MAST_M: f64 = 15.0;
/// Kilometres of horizon per root metre of height, on a 4/3-radius Earth.
const HORIZON_KM: f64 = 4.12;
/// Metres beyond the horizon at which nothing is worth listening for.
const TWILIGHT_M: f64 = 50_000.0;
/// Radius of the Earth, metres, for the little that air bends the beam.
const EARTH_M: f64 = 6_371_000.0;
/// Elevations between which the beam has its full gain, degrees, and how fast it falls off
/// outside, dB per degree. At half a degree 5 dB are missing, as in table 5-1 of ATC-42.
const FULL_GAIN_DEG: [f64; 2] = [3.0, 40.0];
const CUTOFF_DB_DEG: f64 = 2.0;

/// The question on its way up: 59 dBm less 1 dB of cable into an antenna of 21 dB, and a
/// transponder that answers -74 dBm at its antenna. Table 5-1 of ATC-42. Its width and the
/// lead over other transmitters are assumed.
pub(crate) const INTERROGATION: LinkBudget = LinkBudget {
    frequency_hz: 1.030e9,
    radiated_dbm: 59.0 - 1.0 + 21.0,
    weakest_dbm: -74.0,
    bandwidth_hz: 6.0e6,
    lead_db: 10.0,
};

/// One radar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Radar {
    /// Airport it stands at.
    pub(crate) ident: [u8; 4],
    /// Its foot, at its height above mean sea level.
    pub(crate) foot: Geodetic,
    origin: DVec3,
    local: LocalFrame,
    /// Where its antenna points at the start of time, turns.
    start: f64,
}

/// How a radar sees an aircraft.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    /// Turns the antenna has made when its beam last swept over the aircraft.
    pub(crate) turn: i64,
    /// Gain of the antenna at the aircraft's elevation, from its peak, dB.
    pub(crate) gain_db: f64,
}

impl Radar {
    fn new(number: usize, mut row: &[u8]) -> Option<Self> {
        let ident = take(&mut row)?;
        let lat = f64::from(i32::from_le_bytes(take(&mut row)?)) * 1.0e-7;
        let lon = f64::from(i32::from_le_bytes(take(&mut row)?)) * 1.0e-7;
        let elevation_m = f64::from(f32::from_le_bytes(take(&mut row)?));
        let foot = Geodetic::from_degrees(lat, lon, elevation_m);
        Some(Self {
            ident,
            foot,
            origin: geodetic_to_ecef(&foot),
            local: LocalFrame::at(&foot),
            // No two antennas turn in step. The golden ratio keeps them well apart.
            start: (number as f64 * 0.618_033_988_75).fract(),
        })
    }

    /// The radar's name, without the zeros that fill it up.
    pub(crate) fn name(&self) -> String {
        String::from_utf8_lossy(&self.ident)
            .trim_end_matches('\0')
            .to_owned()
    }

    /// How it sees an aircraft at `place`, `msl_m` above the sea, or `None` far below its
    /// horizon.
    pub(crate) fn look(&self, place: DVec3, msl_m: f64, at: SimInstant) -> Option<Look> {
        let away = place - self.origin;
        let root = |height_m: f64| libm::sqrt(height_m.max(0.0));
        let horizon_m = 1_000.0 * HORIZON_KM * (root(self.foot.height_m + MAST_M) + root(msl_m));
        if away.length() > horizon_m + TWILIGHT_M {
            return None;
        }
        let (north, east, up) = (
            away.dot(self.local.north()),
            away.dot(self.local.east()),
            away.dot(self.local.up()),
        );
        let ground_m = libm::hypot(north, east);
        let bent_rad = ground_m / (8.0 * EARTH_M);
        let elevation_deg = (libm::atan2(up, ground_m) + bent_rad).to_degrees();
        let seconds = at.as_seconds();
        let bearing = libm::atan2(east, north) / core::f64::consts::TAU;
        Some(Look {
            turn: libm::floor(self.start + seconds * TURNS_PER_S - bearing) as i64,
            gain_db: gain_db(elevation_deg),
        })
    }
}

fn gain_db(elevation_deg: f64) -> f64 {
    let [low, high] = FULL_GAIN_DEG;
    -CUTOFF_DB_DEG * (low - elevation_deg).max(elevation_deg - high).max(0.0)
}

fn take<const N: usize>(row: &mut &[u8]) -> Option<[u8; N]> {
    let (bytes, tail) = row.split_first_chunk::<N>()?;
    *row = tail;
    Some(*bytes)
}

/// Every radar, sorted by airport.
pub(crate) fn radars() -> &'static [Radar] {
    static ALL: OnceLock<Vec<Radar>> = OnceLock::new();
    ALL.get_or_init(|| {
        let rows = RADARS.as_chunks::<RADAR_BYTES>().0.iter().enumerate();
        rows.filter_map(|(number, row)| Radar::new(number, row))
            .collect()
    })
}
