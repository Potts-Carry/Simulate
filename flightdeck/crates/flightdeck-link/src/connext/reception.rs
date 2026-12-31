//! Count only usable reports. An empty or unsupported packet cannot keep a
//! feature alive. Counters never store rejected payloads.
use super::{
    ConnextBatch, ConnextEvent, ConnextIngestor, decode_ahrs, decode_traffic_payload,
    encode_service_registration, framing,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

pub(super) type Report = Result<(), &'static str>;
const WINDOW: u64 = 10_000;

#[derive(Clone, Debug, Default)]
pub(super) struct Activity {
    pub(super) since: u64,
    times: VecDeque<u64>,
    rejected: u64,
    reason: Option<&'static str>,
}

impl Activity {
    pub(super) fn note(&mut self, now: u64, result: Report) -> Report {
        let result = if self.times.back().is_some_and(|t| *t > now) {
            Err("Old report time")
        } else {
            result
        };
        if let Err(reason) = result {
            self.rejected = self.rejected.wrapping_add(1);
            self.reason = Some(reason);
            return result;
        }
        while self.times.len() >= 128
            || self
                .times
                .front()
                .is_some_and(|t| now.saturating_sub(*t) >= WINDOW)
        {
            self.times.pop_front();
        }
        self.times.push_back(now);
        Ok(())
    }

    pub(super) fn status(&self, now: u64) -> Value {
        let mut recent = self
            .times
            .iter()
            .rev()
            .take_while(|t| now.saturating_sub(**t) < WINDOW);
        let mut status = if let Some(&last) = recent.next() {
            let age = now.saturating_sub(last);
            let (first, count) = recent.fold((last, 0u32), |(_, n), &t| (t, n.wrapping_add(1)));
            let hz = (last > first).then(|| f64::from(count) * 1000. / (last - first) as f64);
            let elapsed = age as f64 / 1000.;
            let detail = hz.map_or_else(
                || format!("Live · {elapsed:.1} s ago"),
                |rate| format!("{rate:.1} Hz · {elapsed:.1} s ago"),
            );
            json!({"state":"live","age_ms":age,"rate_hz":hz,"detail":detail})
        } else {
            let detail = if now.saturating_sub(self.since) < WINDOW {
                "Waiting for data"
            } else {
                "No data from panel"
            };
            json!({"state":"silent","detail":detail})
        };
        if let Some(map) = status.as_object_mut() {
            map.insert("rejected".into(), json!(self.rejected));
            map.insert("reason".into(), json!(self.reason));
        }
        status
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Issues(pub(super) BTreeMap<&'static str, u64>);

impl ConnextIngestor {
    /// Arrival of the latest complete record on this connection.
    pub const fn last_contact_ms(&self) -> Option<u64> {
        self.last_record_ms
    }

    pub(super) fn issue(&mut self, reason: &'static str) {
        let count = self.issues.0.entry(reason).or_default();
        *count = count.wrapping_add(1);
    }

    pub(super) fn reception(&mut self, id: u16, sub: u16, now: u64, report: Report) {
        if !self.caps.offers(id, sub) {
            self.issue("Channel not advertised");
        }
        if let Err(reason) = self.caps.note(id, sub, now, report) {
            self.issue(reason);
        }
    }

    pub(super) fn gps_reception(&mut self) {
        let mut reports = std::mem::take(&mut self.gps.reports);
        for (source, ms, report) in reports.drain(..) {
            self.reception(0x2000 | u16::from(source), 0, ms, report);
        }
        self.gps.reports = reports;
    }

    pub(super) fn receive_service(
        &mut self,
        id: u16,
        sub: u16,
        body: &[u8],
        now: u64,
        batch: &mut ConnextBatch,
    ) {
        let start = batch.events.len();
        let result = match (id, sub) {
            (0x1000..=0x10ff, _) => self.receive_device(id, sub, body, now, batch),
            (0x2010, 0) if body.len() == 2 => Ok(()),
            (0x2110, 0) if body.len() == 1 => Ok(()),
            (0x2100, _) => self.attitude(sub, body, batch),
            (0x2200, 0) => pressure(body)
                .map(|feet| batch.events.push(ConnextEvent::PressureAltitudeFeet(feet))),
            (0x3002, 0) => self.traffic(body, batch),
            (0x3010, 0) => uplink(body, batch),
            (0x5000..=0x50ff, 0x1000) => {
                let [source, _] = id.to_le_bytes();
                self.handle_fpl_service_payload(source, body, now, batch);
                (batch.events.len() > start)
                    .then_some(())
                    .ok_or("No usable route data")
            }
            _ => Err("Unsupported report"),
        };
        self.reception(
            id,
            sub,
            now,
            if body.is_empty() {
                Err("Empty report")
            } else {
                result
            },
        );
    }

    fn receive_device(
        &mut self,
        id: u16,
        sub: u16,
        body: &[u8],
        now: u64,
        batch: &mut ConnextBatch,
    ) -> Report {
        if self.authenticated() && !self.registration_sent {
            batch.writes.extend(encode_service_registration());
            self.registration_sent = true;
            self.subscribe_fast(&mut batch.writes);
        }
        if sub != 0 {
            return Err("Unknown device report");
        }
        let [source, _] = id.to_le_bytes();
        self.device_record(source, body, now, batch)
    }

    fn attitude(&mut self, sub: u16, body: &[u8], batch: &mut ConnextBatch) -> Report {
        self.stats.ahrs_rx_count = self.stats.ahrs_rx_count.wrapping_add(1);
        let Some(att) = decode_ahrs(0, body).filter(|_| sub == 0) else {
            batch.events.push(ConnextEvent::AttitudeUnavailable);
            return Err("Invalid attitude report");
        };
        self.stats.last_ahrs_format = att.format;
        if att.pitch_deg.is_some_and(|pitch| pitch.abs() > 90.) {
            batch.events.push(ConnextEvent::AttitudeUnavailable);
            return Err("Invalid pitch");
        }
        let known = att.magnetic_heading_deg.is_some();
        batch.events.push(ConnextEvent::Attitude(att));
        known.then_some(()).ok_or("Unknown attitude format")
    }

    fn traffic(&mut self, body: &[u8], batch: &mut ConnextBatch) -> Report {
        self.stats.traffic_rx_count = self.stats.traffic_rx_count.wrapping_add(1);
        let Some((&header, slots)) = body.split_first() else {
            return Err("Empty report");
        };
        // The header qualifies ownship only. Salvage every complete target
        // even when the header is unknown or the final slot is truncated.
        let partial = !slots.len().is_multiple_of(super::nmea::TRAFFIC_ENTRY_LEN);
        if partial {
            if header == 0 && slots.len() < super::nmea::TRAFFIC_ENTRY_LEN {
                return Err("Incomplete traffic slot");
            }
            self.issue("Incomplete traffic slot");
        }
        if header != 0 {
            if slots.len() < super::nmea::TRAFFIC_ENTRY_LEN {
                return Err("Unknown traffic header");
            }
            self.issue("Unknown traffic header");
        }
        let (ownship, targets) = decode_traffic_payload(2, body);
        batch
            .events
            .push(ConnextEvent::Traffic { ownship, targets });
        Ok(())
    }
}

fn pressure(body: &[u8]) -> Result<f64, &'static str> {
    let bytes = body
        .first_chunk()
        .copied()
        .ok_or("Invalid pressure length")?;
    let value = f32::from_le_bytes(bytes);
    value
        .is_finite()
        .then_some(f64::from(value))
        .ok_or("Invalid pressure altitude")
}

fn uplink(body: &[u8], batch: &mut ConnextBatch) -> Report {
    let frames = framing::decode_fisb_uplinks(body);
    let valid = !frames.is_empty()
        && body.len() == 1 + 432 * frames.len()
        && body
            .first()
            .is_some_and(|n| usize::from(*n) == frames.len());
    batch
        .events
        .extend(frames.into_iter().map(ConnextEvent::FisBUplink));
    valid.then_some(()).ok_or("Incomplete weather uplink")
}
