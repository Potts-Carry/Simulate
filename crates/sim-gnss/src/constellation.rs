//! Where the satellites are.

use glam::DVec3;
use sim_geo::UtcTime;

#[cfg(test)]
mod tests;

/// 23:59:43 UTC on 31 December 2016, when the slots stood where [`SLOTS`] has them, as Unix
/// time.
const EPOCH_UNIX_S: f64 = 1_483_228_783.0;
/// Radius of the circular orbits, metres.
const ORBIT_M: f64 = 26_559.8e3;
/// Inclination of the orbits.
const INCLINATION_DEG: f64 = 55.0;
/// Turn of the planes about the Earth's axis, degrees a day.
const NODE_DEG_PER_DAY: f64 = -0.0402;
/// Where the Greenwich meridian stood at that moment, degrees from the same origin as the
/// ascending nodes.
const GREENWICH_DEG: f64 = 100.765;
/// Turn of the Earth against the stars, degrees a day.
const EARTH_DEG_PER_DAY: f64 = 360.985_647_366;
/// Degrees along the orbit in a day. Satellites are kept over the same ground tracks: two
/// turns while the Earth turns once under the drifting plane.
const ALONG_DEG_PER_DAY: f64 = 2.0 * (EARTH_DEG_PER_DAY - NODE_DEG_PER_DAY);

/// Right ascension of the ascending node and argument of latitude of every slot, degrees:
/// tables 3.2-1 and 3.2-2 of the performance standard, with B1, D2 and F2 expanded into the
/// pairs that 27 satellites fill.
const SLOTS: [(f64, f64); 27] = [
    (288.85, 239.54),
    (288.85, 133.20),
    (288.85, 343.09),
    (288.85, 13.22),
    (348.85, 66.33),
    (348.85, 37.77),
    (348.85, 144.75),
    (348.85, 281.39),
    (348.85, 175.79),
    (48.85, 83.29),
    (48.85, 343.21),
    (48.85, 311.08),
    (48.85, 212.97),
    (108.85, 106.64),
    (108.85, 254.09),
    (108.85, 229.39),
    (108.85, 6.57),
    (108.85, 138.77),
    (168.85, 168.46),
    (168.85, 274.01),
    (168.85, 37.48),
    (168.85, 305.10),
    (228.85, 210.30),
    (228.85, 331.87),
    (228.85, 305.43),
    (228.85, 76.62),
    (228.85, 106.76),
];

/// Number that the first satellite sending corrections has; the others follow.
pub(crate) const FIRST_CORRECTOR: u8 = 131;
/// Longitudes the satellites of the FAA's wide area augmentation hang over, degrees. From
/// memory.
const CORRECTORS_DEG: [f64; 3] = [-117.0, -125.0, -129.0];
/// Radius of the orbit in which a satellite hangs over one place, metres.
const HANGING_ORBIT_M: f64 = 42_164.0e3;

/// One satellite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Satellite {
    /// Number of its slot from 1 on, or from [`FIRST_CORRECTOR`] on.
    pub(crate) prn: u8,
    /// Its place, Earth-fixed, metres.
    pub(crate) place: DVec3,
}

/// Every satellite as it stands at `utc`.
pub(crate) fn satellites(utc: UtcTime) -> impl Iterator<Item = Satellite> {
    let days = (utc.unix_seconds() - EPOCH_UNIX_S) / 86_400.0;
    let (rise, level) = libm::sincos(INCLINATION_DEG.to_radians());
    let orbiting = (1u8..).zip(SLOTS).map(move |(prn, (node_deg, along_deg))| {
        let turned = |start_deg: f64, rate: f64| (start_deg + rate * days).rem_euclid(360.0);
        // The planes stand nearly still while the Earth turns under them.
        let node_lon = turned(
            node_deg - GREENWICH_DEG,
            NODE_DEG_PER_DAY - EARTH_DEG_PER_DAY,
        );
        let (node_y, node_x) = libm::sincos(node_lon.to_radians());
        let (across, along) = libm::sincos(turned(along_deg, ALONG_DEG_PER_DAY).to_radians());
        let node = DVec3::new(node_x, node_y, 0.0);
        let ahead = DVec3::new(-node_y * level, node_x * level, rise);
        Satellite {
            prn,
            place: (node * along + ahead * across) * ORBIT_M,
        }
    });
    let hanging = (FIRST_CORRECTOR..).zip(CORRECTORS_DEG).map(|(prn, lon)| {
        let (y, x) = libm::sincos(lon.to_radians());
        Satellite {
            prn,
            place: DVec3::new(x, y, 0.0) * HANGING_ORBIT_M,
        }
    });
    orbiting.chain(hanging)
}
