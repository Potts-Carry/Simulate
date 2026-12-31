//! One route poll window. Connext has no reply IDs, so polls overlapping
//! an unanswered request cannot accumulate credit for later deletions.
use super::{
    ConnextBatch, ConnextEvent, ConnextIngestor, encode_control_record,
    plan::{encode_fpn_poll_pair, hold::PanelHold},
};
use core::cell::Cell;
use flightdeck_ownship::{OwnshipState, TelemetryGroup};

#[derive(Clone, Debug, Default)]
pub(super) struct Poll {
    due: Option<u64>,
    changed: Option<(u64, usize)>,
    last: Option<ConnextEvent>,
    active_ms: Option<u64>,
    hold_ms: Option<u64>,
    hold: Option<PanelHold>,
    missing: bool,
    confirmed_here: bool,
    waiting: Cell<bool>,
    partial: Option<bool>,
    solicited: bool,
    position: Option<(u64, f64, f64)>,
}

impl Poll {
    pub(super) fn disconnected(&mut self) -> Self {
        Self {
            hold: self.hold.take(),
            hold_ms: self.hold_ms,
            ..Self::default()
        }
    }

    pub(super) fn start(&mut self, now: u64) {
        self.due = Some(now.saturating_add(5000));
    }

    pub(super) fn active(&mut self, now: u64, event: &ConnextEvent) {
        if self.last.as_ref() != Some(event) {
            self.last = Some(event.clone());
            self.changed = Some((now, 0));
        }
        self.active_ms = Some(now);
    }

    // Eligibility belongs to the first byte, not the completion time.
    pub(super) fn buffered(&mut self) {
        self.partial.get_or_insert(self.waiting.get());
    }

    pub(super) fn record(&mut self, frame: &[u8]) {
        let pending = self.partial.take().unwrap_or_else(|| self.waiting.get());
        if matches!(
            frame,
            [
                _,
                _,
                _,
                super::DATA_KIND | super::framing::FRAG_FIRST_KIND,
                2,
                80,
                0,
                16,
                ..
            ]
        ) {
            self.solicited = pending;
        }
    }

    pub(super) fn route(&mut self, now: u64, hold: Option<PanelHold>, text: &str) {
        let asked = self.waiting.replace(false) && self.solicited;
        if let Some(h) = hold {
            self.hold = Some(h);
            self.confirmed_here = true;
            self.hold_ms = Some(now);
            self.missing = false;
        } else if asked && self.hold.is_some() && omission(text) {
            if self.missing {
                self.hold = None;
                self.hold_ms = None;
            }
            self.missing = true;
        }
    }

    fn burst(&mut self, now: u64) -> bool {
        let Some((start, index)) = self.changed else {
            return false;
        };
        let elapsed = now.saturating_sub(start);
        let next = [300, 1000, 3000].partition_point(|&ms| ms <= elapsed);
        self.changed = (next < 3).then_some((start, next));
        next > index
    }

    pub(super) fn tick(&mut self, now: u64, batch: &mut ConnextBatch) {
        let fast = self.burst(now);
        if self.due.is_some_and(|t| now >= t) {
            self.start(now);
            batch.writes.push(self.pair());
        } else if fast {
            self.waiting.set(true);
            batch.writes.push(encode_control_record(
                b"\x00\x00\x00\x00\x01\x02\x50\x00\x10",
            ));
        }
    }

    pub(super) fn pair(&self) -> Vec<u8> {
        self.waiting.set(true);
        encode_fpn_poll_pair()
    }

    fn latest(events: &[ConnextEvent], now: u64) -> Option<(u64, f64, f64)> {
        events.iter().rev().find_map(|event| match event {
            ConnextEvent::Position(fix) if fix.fix_valid => Some((
                fix.received_ms.unwrap_or(now),
                fix.latitude_deg,
                fix.longitude_deg,
            )),
            _ => None,
        })
    }

    pub(super) fn observe(&mut self, events: &[ConnextEvent], now: u64) {
        self.position = Self::latest(events, now).or(self.position);
    }

    pub(super) fn aircraft(&self, now: u64, events: &[ConnextEvent]) -> OwnshipState {
        let mut own = OwnshipState::default();
        if let Some((_, lat, lon)) = Self::latest(events, now)
            .or(self.position)
            .filter(|(t, _, _)| now.saturating_sub(*t) <= 5000)
        {
            own.gnss_valid = true;
            own.latitude_deg = Some(lat);
            own.longitude_deg = Some(lon);
        }
        own
    }
}

impl ConnextIngestor {
    /// Set the current live (including fallback) position for OBS discrimination.
    pub fn set_panel_position(&mut self, own: &OwnshipState) {
        self.poll.position = own
            .clock
            .timestamp_ms(TelemetryGroup::Position)
            .zip(own.latitude_deg.zip(own.longitude_deg))
            .filter(|_| own.gnss_valid)
            .map(|(t, (lat, lon))| (t, lat, lon));
    }

    /// Confirmed annotation, retained until two separately solicited omissions.
    #[must_use]
    pub fn panel_hold(&self) -> Option<&PanelHold> {
        self.poll.hold.as_ref()
    }

    /// Whether this connection has supplied the retained hold.
    #[must_use]
    pub fn hold_confirmed(&self) -> bool {
        self.poll.confirmed_here && self.panel_hold().is_some()
    }

    /// Receipt times of the active command and committed hold, independently.
    #[must_use]
    pub const fn guidance_times(&self) -> (Option<u64>, Option<u64>) {
        (self.poll.active_ms, self.poll.hold_ms)
    }
}

// The GFP parser intentionally recovers partial waypoints. Recovery is not
// evidence that the panel returned a complete route with no hold.
fn omission(text: &str) -> bool {
    if text == "FPN/RP" {
        return true;
    }
    let Some(rest) = text.strip_prefix("FPN/RP:") else {
        return false;
    };
    let mut segments = rest.split(':');
    let mut point = false;
    let (mut on, mut of) = (false, false);
    while let Some(tag) = segments.next() {
        let Some(value) = segments.next().filter(|s| !s.is_empty()) else {
            return false;
        };
        if !super::plan::gfp::is_known_tag(tag) || tag == "H" {
            return false;
        }
        if matches!(tag, "F" | "DA" | "AA" | "ON" | "OF") {
            if !super::plan::gfp::complete_point(tag, value) {
                return false;
            }
            match tag {
                "ON" => on = true,
                "OF" => of = true,
                _ => point = true,
            }
        }
    }
    point || (on && of)
}
