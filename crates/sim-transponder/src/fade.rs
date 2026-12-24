//! How far an aircraft's own shape spoils its antenna.

use sim_rf::GateNoise;

/// Spread of an aircraft antenna's gain over the directions a signal comes from, dB.
///
/// Read off MIT Lincoln Laboratory report ATC-42, figure 5-2: in level flight, with a single
/// antenna, a typical aircraft falls 4 dB short of an isotropic antenna one time in ten and
/// 8 dB one time in a hundred.
pub(crate) const SPREAD_DB: f64 = 3.3;
/// Links that are further than this from closing are not worth a look at the terrain, dB. A
/// fade in their favour this large does not happen.
pub(crate) const HOPELESS_DB: f64 = 20.0;

/// Gain of the aircraft antenna for signal number `number` from `sender`, dB.
pub(crate) fn draw_db(seed: u64, sender: u32, number: i64) -> f64 {
    let key = (u128::from(sender) << 64) | u128::from(number as u64);
    SPREAD_DB * GateNoise::of_radial(seed, key).gaussian(0)
}
