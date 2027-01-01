//! Offline diagnostics using the same validation, epoch join and recovery as the live receiver.
use super::{ConnextEvent, ConnextGroundVector, ConnextPositionFix, Receiver};

/// Passive flight-test view of the normal GPS epoch join and fallback policy.
#[derive(Default)]
pub struct EpochMonitor {
    receiver: Receiver,
    events: Vec<ConnextEvent>,
}
impl EpochMonitor {
    /// Advance the receiver and return the most recent complete fast epoch's
    /// arrival time, if fast mode is active. No link or subscription is created.
    pub fn observe(&mut self, now: u64, src: u8, data: &[u8]) -> Option<u64> {
        let r = &mut self.receiver;
        r.observed.get_or_insert_with(Vec::new).clear();
        self.events.clear();
        r.drain(now, &mut self.events);
        r.push(src, data, now, &mut self.events);
        r.drain(now, &mut self.events);
        r.recover(now, &mut self.events);
        if r.active {
            r.streak.back().copied()
        } else {
            None
        }
    }
    /// UTC milliseconds, unwrapped through midnight, of complete fast epochs in this read.
    #[must_use]
    pub fn fast_times(&self) -> &[i64] {
        self.receiver.observed.as_deref().unwrap_or_default()
    }
    /// Newest position emitted in this read with its own optional ground vector.
    #[must_use]
    pub fn position(&self) -> Option<(ConnextPositionFix, Option<ConnextGroundVector>)> {
        let mut vector = None;
        for event in self.events.iter().rev() {
            match event {
                ConnextEvent::GroundVector(v) => vector = Some(*v),
                ConnextEvent::Position(p) => return Some((*p, vector)),
                _ => {}
            }
        }
        None
    }
}
