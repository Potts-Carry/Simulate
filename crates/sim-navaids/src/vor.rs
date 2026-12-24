//! The VHF omnidirectional range.

use crate::station::Sight;

/// Antenna height over the ground, metres: on the roof of the hut under it. Assumed.
pub(crate) const MAST_M: f64 = 5.0;
/// Elevation above which the aircraft is in the cone of confusion over the station, where
/// the signal turns with the aircraft's own few metres, degrees. Assumed: the signal is
/// promised only up to 40 degrees, and sets lose it somewhat higher.
const CONE_DEG: f64 = 60.0;

/// Power radiated toward the horizon by a station of FAA service `class`, dBm: the typical
/// powers of ICAO's frequency planning handbook (Doc 9718, volume II) for the ranges the
/// classes are built for.
pub(crate) fn radiated_dbm(class: u8) -> f64 {
    30.0 + match class {
        b'H' | b'W' => 23.0,
        b'V' => 20.0,
        _ => 17.0,
    }
}

/// Loss of the antenna toward the aircraft against the horizon, dB: a loop lying flat
/// radiates nothing straight up.
pub(crate) fn pattern_loss_db(sight: &Sight) -> f64 {
    let level = (sight.ground_m() / sight.slant_m().max(1.0)).max(1.0e-3);
    -20.0 * libm::log10(level)
}

/// The magnetic radial the aircraft is on, degrees, outside the cone.
pub(crate) fn radial_deg(sight: &Sight, variation_deg: f64) -> Option<f64> {
    let elevation = libm::atan2(sight.up_m, sight.ground_m()).to_degrees();
    (elevation < CONE_DEG && sight.ground_m() > MAST_M)
        .then(|| (sight.bearing_rad().to_degrees() - variation_deg).rem_euclid(360.0))
}
