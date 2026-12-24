//! How well the satellites in use fix the position.

use glam::{DMat4, DVec3, DVec4};

use crate::antenna::CHIPS_PER_S;

#[cfg(test)]
mod tests;

/// Metres the signal travels while it sends one chip.
const CHIP_M: f64 = 299_792_458.0 / CHIPS_PER_S;
/// Bandwidth of the loop that follows the code, hertz, and seconds it listens before each
/// correction. Usual values for a set that is helped by the carrier.
const LOOP_HZ: f64 = 1.0;
const LISTEN_S: f64 = 0.02;
/// Chips between the early and the late copy of the code, in a front end 20 MHz wide, and
/// what stands for them in the formula of Betz for such a front end, which cannot resolve
/// them fully. N. Kim, University of Calgary, 2006, equation 2.14.
const SPACING_CHIPS: f64 = 0.1;
const RESOLVED_CHIPS: f64 = 0.072_9;
/// Standard deviation of a range without its noise, metres: with the corrections of a
/// satellite service (assumed), and without them, from the performance standard's current
/// figures, page B-26.
const CORRECTED_M: f64 = 0.5;
const PLAIN_M: f64 = 4.4;
/// Standard deviation that the receiver has to reckon with when it vouches for a position,
/// metres. Assumed, so that the limits come out as wide as receivers show them.
const VOUCHED_CORRECTED_M: f64 = 2.5;
const VOUCHED_PLAIN_M: f64 = 12.0;
/// Standard deviations within which the position is guaranteed to lie: across the ground and
/// in height.
const VOUCHED_ACROSS: f64 = 6.0;
const VOUCHED_UP: f64 = 5.33;
/// From one standard deviation to 95 %, equations B-9 and B-10 of the performance standard.
const NINETY_FIVE_ACROSS: f64 = 1.73;
const NINETY_FIVE_UP: f64 = 1.96;
/// Fewest satellites that give a position across the ground with the last height held, that
/// give the height as well, and that still betray a wrong one among them.
const FEWEST: usize = 3;
const FEWEST_WITH_HEIGHT: usize = 4;
const FEWEST_VOUCHED: usize = 5;
/// Standard deviation of a height that is held for want of a satellite, metres. Assumed.
const HELD_M: f64 = 50.0;
/// A position no better than this is none, metres: 0.3 NM. Assumed.
const WORST_M: f64 = 555.6;

/// Two distances, across the ground and in height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    /// Across the ground, metres.
    pub horizontal_m: f64,
    /// In height, metres.
    pub vertical_m: f64,
}

/// What a receiver can say of the position it has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solution {
    /// The position errs by less than this in 95 % of cases.
    pub accuracy: Bounds,
    /// The receiver vouches that the position errs by no more than this. It cannot with too
    /// few satellites.
    pub protection: Option<Bounds>,
    /// Whether the corrections of a satellite service are in use.
    pub corrected: bool,
    /// Whether the height is the last one known, since there is a satellite too few to
    /// measure it.
    pub height_held: bool,
    /// How many times worse the position is for what interference does to the satellites: 1
    /// when it does nothing.
    pub strain: f64,
}

/// A satellite in use: the unit vector toward it, north-east-down, and its carrier-to-noise
/// ratio, dB-Hz.
pub(crate) type Sight = (DVec3, f64);

/// Standard deviation that noise gives a range measured at `cn0_db_hz`, metres.
fn noise_m(cn0_db_hz: f64) -> f64 {
    let ratio = libm::pow(10.0, 0.1 * cn0_db_hz);
    let squaring = 1.0 + 2.0 / (LISTEN_S * ratio * (2.0 - SPACING_CHIPS));
    let loop_share = LOOP_HZ * (1.0 - 0.5 * LOOP_HZ * LISTEN_S) / (2.0 * ratio);
    CHIP_M * libm::sqrt(loop_share * RESOLVED_CHIPS * squaring)
}

/// Standard deviations of a position from `sights`, whose ranges err by `range_m` and by
/// their noise.
fn spread(sights: &[Sight], range_m: f64) -> Option<Bounds> {
    if sights.len() < FEWEST {
        return None;
    }
    let mut normal = DMat4::ZERO;
    if sights.len() < FEWEST_WITH_HEIGHT {
        normal.z_axis.z = 1.0 / (HELD_M * HELD_M);
    }
    for &(toward, cn0_db_hz) in sights {
        let variance = range_m * range_m + noise_m(cn0_db_hz).powi(2);
        let row = DVec4::new(toward.x, toward.y, toward.z, 1.0);
        let column = |weight: f64| row * weight / variance;
        normal += DMat4::from_cols(column(row.x), column(row.y), column(row.z), column(row.w));
    }
    let covariance = normal.inverse();
    let across = covariance.x_axis.x + covariance.y_axis.y;
    let up = covariance.z_axis.z;
    let known = across.is_finite() && up.is_finite() && across > 0.0 && up > 0.0;
    known.then(|| Bounds {
        horizontal_m: libm::sqrt(across),
        vertical_m: libm::sqrt(up),
    })
}

/// What `sights` make of the position. `quiet` are the satellites there would be without
/// interference.
pub(crate) fn solve(sights: &[Sight], quiet: &[Sight], corrected: bool) -> Option<Solution> {
    let pick = |plain_m, corrected_m| if corrected { corrected_m } else { plain_m };
    let range_m = pick(PLAIN_M, CORRECTED_M);
    let now = spread(sights, range_m)?;
    let accuracy = Bounds {
        horizontal_m: NINETY_FIVE_ACROSS * now.horizontal_m,
        vertical_m: NINETY_FIVE_UP * now.vertical_m,
    };
    if accuracy.horizontal_m > WORST_M {
        return None;
    }
    let vouched = (sights.len() >= FEWEST_VOUCHED)
        .then(|| spread(sights, pick(VOUCHED_PLAIN_M, VOUCHED_CORRECTED_M)))
        .flatten();
    let strain = if sights == quiet {
        1.0
    } else {
        spread(quiet, range_m).map_or(1.0, |best| (now.horizontal_m / best.horizontal_m).max(1.0))
    };
    Some(Solution {
        accuracy,
        protection: vouched.map(|limit| Bounds {
            horizontal_m: VOUCHED_ACROSS * limit.horizontal_m,
            vertical_m: VOUCHED_UP * limit.vertical_m,
        }),
        corrected,
        height_held: sights.len() < FEWEST_WITH_HEIGHT,
        strain,
    })
}
