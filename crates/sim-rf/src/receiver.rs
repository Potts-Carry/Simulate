//! What the receiver makes of the power at its antenna.

use core::f64::consts::TAU;

#[cfg(test)]
mod tests;

/// Scale from a 53-bit integer to the unit interval.
const UNIT_SCALE: f64 = 1.0 / (1u64 << 53) as f64;

/// The SplitMix64 finaliser: every input bit reaches every output bit.
fn mix(value: u64) -> u64 {
    let mut z = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Uniform on `(0, 1]`.
fn unit(bits: u64) -> f64 {
    ((bits >> 11).wrapping_add(1)) as f64 * UNIT_SCALE
}

/// The noise of one gate of one radial. It depends on nothing else, so a radial
/// is the same whichever call paints it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateNoise {
    radial_key: u64,
}

impl GateNoise {
    /// The noise of radial number `radial` of a set seeded with `seed`.
    #[must_use]
    pub fn of_radial(seed: u64, radial: u128) -> Self {
        let low = radial as u64;
        let high = (radial >> 64) as u64;
        Self {
            radial_key: mix(mix(mix(seed) ^ low) ^ high),
        }
    }

    /// One zero-mean, unit-variance Gaussian draw, by Box-Muller.
    #[must_use]
    pub fn gaussian(self, gate: u32) -> f64 {
        let first = mix(self.radial_key ^ u64::from(gate));
        let second = mix(first);
        libm::sqrt(-2.0 * libm::log(unit(first))) * libm::cos(TAU * unit(second))
    }

    /// One draw on `[0, 1)`, every value as likely as another.
    #[must_use]
    pub fn uniform(self, gate: u32) -> f64 {
        1.0 - unit(mix(self.radial_key ^ u64::from(gate)))
    }

    /// Mean of `looks` independent echo powers whose true mean is one.
    ///
    /// Echo from countless drops or waves has exponentially distributed power,
    /// so the mean of several looks follows a gamma law. The Wilson-Hilferty
    /// cube turns one Gaussian draw into it.
    #[must_use]
    pub fn speckle(self, gate: u32, looks: f64) -> f64 {
        let ninth = 1.0 / (9.0 * looks.max(1.0));
        let root = 1.0 - ninth + self.gaussian(gate) * libm::sqrt(ninth);
        root.max(0.0).powi(3)
    }
}

/// Mean power over which an average of `looks` counts as an echo, relative to
/// the noise: three standard deviations clear of it.
#[must_use]
pub fn detection_ratio(looks: f64) -> f64 {
    1.0 + 3.0 / libm::sqrt(looks.max(1.0))
}
