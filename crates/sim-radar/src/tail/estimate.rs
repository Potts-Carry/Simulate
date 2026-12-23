//! How well a burst of pulses measures an echo's strength and speed.
//!
//! The statistics stand for the pulses themselves, which are not simulated in
//! flight: a test beside them runs the pulses and compares.

use core::f64::consts::PI;

use sim_rf::GateNoise;

#[cfg(test)]
mod tests;

/// Echo weaker than the noise gives no speed worth showing.
const LEAST_SIGNAL_TO_NOISE: f64 = 1.0;

/// The bursts one gate is measured from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Bursts {
    /// Pulses in one burst.
    pub(super) pulses: f64,
    /// Stretches of range the pulse tells apart within the gate, each heard
    /// for itself.
    pub(super) cells: f64,
    /// Fastest speed that reads true, m/s.
    pub(super) nyquist_m_s: f64,
}

/// `speed_m_s` wrapped into the span a set can tell apart, from minus to plus
/// `nyquist_m_s`.
pub(super) fn folded(speed_m_s: f64, nyquist_m_s: f64) -> f64 {
    let span = 2.0 * nyquist_m_s;
    speed_m_s - span * libm::floor(speed_m_s / span + 0.5)
}

impl Bursts {
    /// Pulses that echo alike because the rain has not shuffled itself between
    /// them, for a spread of speeds `spread_m_s`.
    ///
    /// It is the sum of the squared correlation over all pairs of pulses in a
    /// burst: every pulse for rain that stands still, one for rain in turmoil.
    fn alike(&self, spread_m_s: f64) -> f64 {
        let width = spread_m_s / (2.0 * self.nyquist_m_s);
        let still = 1.0 / (self.pulses * self.pulses);
        (1.0 / libm::sqrt(still + 4.0 * PI * width * width)).clamp(1.0, self.pulses)
    }

    /// Looks a power average is worth, given the signal's share of the noise.
    pub(super) fn looks(&self, signal_to_noise: f64, spread_m_s: f64) -> f64 {
        let s = signal_to_noise.max(0.0);
        let scatter = s * s * self.alike(spread_m_s) + 2.0 * s + 1.0;
        self.pulses * self.cells * (s + 1.0) * (s + 1.0) / scatter
    }

    /// Standard error of the speed read from the phase between pulses, m/s:
    /// Zrnic's pulse-pair variance (1977) for a Gaussian spread of speeds.
    fn speed_error_m_s(&self, signal_to_noise: f64, spread_m_s: f64) -> f64 {
        let width = spread_m_s / (2.0 * self.nyquist_m_s);
        let alike_after = |pulses: f64| libm::exp(-2.0 * (PI * width * pulses).powi(2));
        let next = alike_after(1.0);
        let noise = 1.0 / signal_to_noise;
        let shuffled = (1.0 - next * next) * self.alike(spread_m_s);
        let hiss = noise * noise + 2.0 * noise * (1.0 - alike_after(2.0));
        let pairs = 8.0 * PI * PI * self.pulses * self.cells * next * next;
        2.0 * self.nyquist_m_s * libm::sqrt((shuffled + hiss) / pairs)
    }

    /// The speed the set reads, wrapped, from an echo that truly moves at
    /// `speed_m_s`, or `None` where the noise hides it.
    pub(super) fn read_speed(
        &self,
        speed_m_s: f64,
        signal_to_noise: f64,
        spread_m_s: f64,
        noise: GateNoise,
        gate: u32,
    ) -> Option<f64> {
        if signal_to_noise.is_nan() || signal_to_noise < LEAST_SIGNAL_TO_NOISE {
            return None;
        }
        // An error over the whole span reads any speed as well as another.
        let error = self
            .speed_error_m_s(signal_to_noise, spread_m_s)
            .min(2.0 * self.nyquist_m_s);
        let read = speed_m_s + error * noise.gaussian(gate);
        Some(folded(read, self.nyquist_m_s))
    }
}
