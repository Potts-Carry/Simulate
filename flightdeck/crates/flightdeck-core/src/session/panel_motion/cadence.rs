//! Qualify the nominal sample period independently of heading continuity.
use std::collections::VecDeque;

const MIN_SPAN_MS: u64 = 2000;
const MIN_INTERVAL_MS: u64 = 160;
const MAX_INTERVAL_MS: u64 = 250;
// One extra interval smooths batches while limiting the time a changed
// cadence can hide behind older arrivals near the edges of the band.
const LOOKBACK_MS: u64 = MIN_SPAN_MS + MAX_INTERVAL_MS;
// A full queue in this time span is already far faster than the allowed band.
const CAPACITY: usize = 64;

#[derive(Default)]
pub(super) struct Cadence {
    arrivals: VecDeque<u64>,
    pub(super) rejected: u64,
}

impl Cadence {
    /// Called once per ordered report, including those batched at the same time.
    pub(super) fn observe(&mut self, now: u64) -> bool {
        if self
            .arrivals
            .back()
            .is_some_and(|last| now - last >= MIN_SPAN_MS)
        {
            self.arrivals.clear();
        }
        // Keep the arrival just before the window boundary to avoid
        // shortening the measured span when a record is late or missing.
        while self
            .arrivals
            .get(1)
            .is_some_and(|next| now - next >= LOOKBACK_MS)
            || self.arrivals.len() >= CAPACITY
        {
            self.arrivals.pop_front();
        }
        self.arrivals.push_back(now);
        let Some(first) = self.arrivals.front() else {
            return false;
        };
        let span = now - first;
        if span < MIN_SPAN_MS && self.arrivals.len() < CAPACITY {
            return false;
        }
        // Compare the mean without rounding fractional milliseconds.
        let intervals = (self.arrivals.len() - 1) as u64;
        let qualified = (MIN_INTERVAL_MS * intervals..=MAX_INTERVAL_MS * intervals).contains(&span);
        if !qualified {
            self.rejected = self.rejected.wrapping_add(1);
        }
        qualified
    }
}
