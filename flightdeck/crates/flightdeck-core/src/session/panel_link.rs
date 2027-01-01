//! Keep the loss timer across transport resets, independently of the route.
//! Start the one visible interval on the first receiver poll after a loss.
use flightdeck_link::connext::{ConnextEvent, ConnextIngestor};
use std::cell::Cell;

#[derive(Default)]
pub(super) struct Link {
    last: Option<u64>,
    shown: Cell<Option<u64>>,
}

impl Link {
    pub(super) fn observe(&mut self, link: &ConnextIngestor, events: &[ConnextEvent], now: u64) {
        if link.last_contact_ms() != Some(now) || self.last.is_some_and(|t| t >= now) {
            return;
        }
        // Observer links can provide telemetry without the write handshake.
        if link.authenticated() || events.iter().any(telemetry) {
            self.last = Some(now);
            self.shown.set(None);
        }
    }

    pub(super) fn silent(&self, now: u64) -> bool {
        self.last.is_some_and(|t| now.saturating_sub(t) >= 5000)
    }

    pub(super) fn notice(&self, now: u64) -> Option<&'static str> {
        if !self.silent(now) {
            return None;
        }
        let start = self.shown.get().unwrap_or_else(|| {
            self.shown.set(Some(now));
            now
        });
        (now.saturating_sub(start) < 5000).then_some("Panel link lost")
    }
}

fn telemetry(event: &ConnextEvent) -> bool {
    match event {
        ConnextEvent::Control(_) | ConnextEvent::Restart | ConnextEvent::AttitudeUnavailable => {
            false
        }
        ConnextEvent::Attitude(att) => att.magnetic_heading_deg.is_some(),
        _ => true,
    }
}
