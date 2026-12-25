//! How strong a satellite is, and what the antenna on an aircraft's back makes of a wave.

use sim_rf::Band;

/// The civil signal on L1.
pub(crate) const L1_HZ: f64 = 1_575.42e6;
/// Chips of the civil code in a second.
pub(crate) const CHIPS_PER_S: f64 = 1.023e6;
/// The band the receiver's front end lets through. Assumed: a set that uses satellite
/// corrections is built about this wide.
pub(crate) const FRONT_END: Band = Band {
    center_hz: L1_HZ,
    width_hz: 20.0e6,
};
/// Noise of the receiver and the sky, dBm in one hertz: thermal noise and a noise figure of
/// 2.5 dB. It puts a satellite halfway up at 46 dB-Hz, as receivers show it.
pub(crate) const NOISE_DBM_HZ: f64 = -171.5;
/// The antenna's gain is nowhere greater, dB.
pub(crate) const PEAK_DB: f64 = 3.0;

/// Received power against height above the horizon in degrees, dBm at a circularly polarised
/// antenna of no gain. IS-GPS-200N, figure 6-1, at the end of a satellite's life.
const POWER_DBM: [(f64, f64); 6] = [
    (5.0, -128.5),
    (20.0, -127.4),
    (40.0, -126.4),
    (60.0, -127.3),
    (80.0, -128.2),
    (90.0, -128.5),
];
/// Gain of an installed antenna against height above its own horizon in degrees, dB. Above it,
/// midway between the least and the most that RTCA lets an analysis assume; below it the most,
/// which is what lets a transmitter on the ground in. Both as the LightSquared assessment of
/// 2011 prints them, figures 1-7 and 1-8.
const GAIN_DB: [(f64, f64); 6] = [
    (-30.0, -10.0),
    (0.0, -4.75),
    (10.0, -0.75),
    (20.0, 0.75),
    (75.0, 1.75),
    (90.0, 1.75),
];

/// The value of `table` at `at`, on straight lines between its points and level beyond them.
fn along(table: &[(f64, f64)], at: f64) -> f64 {
    let mut before: Option<(f64, f64)> = None;
    for &(place, value) in table {
        if at <= place {
            return before.map_or(value, |(from, first)| {
                first + (value - first) * (at - from) / (place - from)
            });
        }
        before = Some((place, value));
    }
    before.map_or(0.0, |(_, value)| value)
}

/// Power of a satellite `elevation_deg` above the horizon, dBm.
pub(crate) fn satellite_dbm(elevation_deg: f64) -> f64 {
    along(&POWER_DBM, elevation_deg)
}

/// Gain toward a wave from `elevation_deg` above the plane the antenna lies in, dB.
pub(crate) fn gain_db(elevation_deg: f64) -> f64 {
    along(&GAIN_DB, elevation_deg)
}
