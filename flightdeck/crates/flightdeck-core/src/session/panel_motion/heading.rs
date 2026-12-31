//! Robust slope on the nominal 5 Hz grid, published only after cadence qualification.
use std::collections::VecDeque;

const STEPS: usize = 5;
const WARM_UP_MS: u64 = 600;

#[derive(Default)]
pub(super) struct HeadingWindow {
    start_ms: Option<u64>,
    increments: VecDeque<f64>,
}

impl HeadingWindow {
    /// Each increment is a shortest signed step of the unwrapped heading.
    /// Use sample order for the slope. Bluetooth can deliver several steps
    /// together, so only continuity and warm-up use the transport clock.
    pub(super) fn push(&mut self, then: u64, now: u64, delta_deg: f64) -> Option<f64> {
        let start = *self.start_ms.get_or_insert(then);
        if self.increments.len() == STEPS {
            self.increments.pop_front();
        }
        self.increments.push_back(delta_deg);
        if now - start < WARM_UP_MS || self.increments.len() < 3 {
            return None;
        }

        // The mean step is the window's secant slope in degrees/sample.
        // Trim one extreme at each end so one lost report (a double step)
        // cannot bias the slope in either direction.
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut sum = 0.;
        for &step in &self.increments {
            min = min.min(step);
            max = max.max(step);
            sum += step;
        }
        let degrees_per_sample = (sum - min - max) / (self.increments.len() - 2) as f64;
        Some((degrees_per_sample * 5.).to_radians())
    }
}
