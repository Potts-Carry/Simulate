//! Bounded per-cadence NMEA assembly. GSA has no UTC: associate it only
//! with the adjacent fix on the same cadence inside the 150 ms join window.
use super::{
    ConnextEvent,
    nmea::{self, ConnextGroundVector, ConnextPositionFix},
};
use std::collections::{BTreeMap, VecDeque};

const DAY: i64 = 86_400_000;
const WAIT: u64 = 150;

#[derive(Debug, Clone, Default)]
struct Epoch {
    first: u64,
    gga: Option<ConnextPositionFix>,
    rmc: Option<ConnextPositionFix>,
    vector: Option<ConnextGroundVector>,
    gsa: bool,
}

impl Epoch {
    fn complete(&self) -> bool {
        self.gsa && self.gga.is_some_and(|p| p.fix_valid) && self.rmc.is_some_and(|p| p.fix_valid)
    }

    fn emit(self, out: &mut Vec<ConnextEvent>) {
        let fix = self.gga.filter(|p| p.fix_valid).or(self.rmc).or(self.gga);
        if let Some(pos) = fix {
            out.push(ConnextEvent::Position(pos));
        }
        if let Some(v) = self.vector {
            out.push(ConnextEvent::GroundVector(v));
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Lane {
    pending: BTreeMap<i64, Epoch>,
    preceding_gsa: Option<u64>,
    latest: Option<i64>,
    finished: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Receiver {
    slow: Lane,
    fast: Lane,
    fragments: BTreeMap<u8, (Vec<u8>, u64)>,
    reference: Option<i64>,
    emitted: Option<i64>,
    streak: VecDeque<u64>,
    motion_without_track: Option<u64>,
    pub(super) now: u64,
    pub(super) active: bool,
    pub(super) bad: u64,
    pub(super) missing: u64,
}

fn utc_ms(text: &str) -> Option<i64> {
    let (hms, frac) = text.split_once('.').unwrap_or((text, ""));
    if hms.len() != 6 || !hms.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let raw = hms.parse::<i64>().ok()?;
    let (h, m, s) = (raw / 10000, raw / 100 % 100, raw % 100);
    if h >= 24 || m >= 60 || s >= 60 {
        return None;
    }
    let ms = frac
        .bytes()
        .chain([b'0'; 3])
        .take(3)
        .fold(0i64, |x, c| x * 10 + i64::from(c - b'0'));
    Some(((h * 60 + m) * 60 + s) * 1000 + ms)
}

pub(super) fn verified(text: &str) -> Option<&str> {
    let Some((body, sum)) = text.split_once('*') else {
        return Some(text);
    };
    let xor = body.strip_prefix('$')?.bytes().fold(0, |acc, b| acc ^ b);
    (sum.len() == 2
        && sum.bytes().all(|b| b.is_ascii_hexdigit())
        && u8::from_str_radix(sum, 16).ok() == Some(xor))
    .then_some(body)
}

impl Receiver {
    pub(super) fn disable_fast(&mut self) {
        self.fast = Lane::default();
        self.active = false;
        self.streak.clear();
        self.fragments.retain(|id, _| id % 2 == 0);
    }

    pub(super) fn push(&mut self, src: u8, body: &[u8], now: u64, out: &mut Vec<ConnextEvent>) {
        if !matches!(src, 0..=5 | 16) {
            return;
        }
        let (mut buf, previous) = self.fragments.remove(&src).unwrap_or_default();
        let mut stamp = previous;
        for &b in body {
            if b == b'$' || matches!(b, b'\r' | b'\n' | 0) {
                if !buf.is_empty() {
                    self.sentence(src, &buf, if b == b'$' { stamp } else { now }, out);
                    buf.clear();
                }
                if b != b'$' {
                    continue;
                }
            }
            if buf.len() < 256 && (!buf.is_empty() || b == b'$') {
                buf.push(b);
                stamp = now;
            } else {
                buf.clear();
            }
        }
        if buf.is_empty() {
            return;
        }
        if buf
            .iter()
            .position(|b| *b == b'*')
            .is_some_and(|i| buf.len() >= i + 3)
        {
            self.sentence(src, &buf, now, out);
        } else {
            // A bare record may still be followed by a split checksum.
            self.fragments.insert(src, (buf, now));
            self.bare_group(src % 2, out);
        }
    }

    fn bare_group(&mut self, lane: u8, out: &mut Vec<ConnextEvent>) {
        let sources = [lane, lane + 2, lane + 4];
        // CRLF and checksum are both optional on record-delimited transports.
        let tags: [(&[u8], usize); 3] = [(b"GGA", 14), (b"RMC", 11), (b"GSA", 17)];
        let ready = sources.iter().zip(tags).all(|(id, (tag, count))| {
            self.fragments.get(id).is_some_and(|(buf, _)| {
                buf.get(3..6) == Some(tag)
                    && !buf.contains(&b'*')
                    && buf.iter().filter(|b| **b == b',').count() >= count
            })
        });
        if ready {
            for id in sources {
                if let Some((buf, ms)) = self.fragments.remove(&id) {
                    self.sentence(id, &buf, ms, out);
                }
            }
        }
    }

    fn flush_bare(&mut self, now: u64, out: &mut Vec<ConnextEvent>) {
        if self.fragments.is_empty() {
            return;
        }
        for src in [0, 1, 2, 3, 4, 5, 16] {
            if self
                .fragments
                .get(&src)
                .is_some_and(|(_, t)| now.saturating_sub(*t) >= WAIT)
                && let Some((buf, stamp)) = self.fragments.remove(&src)
            {
                self.sentence(src, &buf, stamp, out);
            }
        }
    }

    fn sentence(&mut self, src: u8, buf: &[u8], now: u64, out: &mut Vec<ConnextEvent>) {
        let Ok(text) = std::str::from_utf8(buf) else {
            return;
        };
        if text.is_empty() {
            return;
        }
        let Some(body) = verified(text) else {
            self.bad = self.bad.wrapping_add(1);
            return;
        };
        if text == body {
            self.missing = self.missing.wrapping_add(1);
        }
        if let Some(vel) = nmea::decode_nmea_velocity3d(buf) {
            out.push(ConnextEvent::Velocity3d(vel));
            return;
        }
        let fast = src % 2 == 1;
        let lane = if fast { &mut self.fast } else { &mut self.slow };
        let mut fields = body.split(',');
        let tag = fields.next();
        if matches!(tag, Some("$GPGSA" | "$GNGSA")) {
            if !matches!(fields.next(), Some("A" | "M"))
                || !matches!(fields.next(), Some("2" | "3"))
                || fields.count() < 15
            {
                return;
            }
            if let Some(ep) = lane.latest.and_then(|t| lane.pending.get_mut(&t)) {
                ep.gsa = true;
            } else {
                lane.preceding_gsa = Some(now);
            }
        } else {
            let Some(pos) = nmea::decode_nmea_position(buf) else {
                return;
            };
            let Some(raw) = fields.next().and_then(utc_ms) else {
                return;
            };
            let anchor = self.reference.unwrap_or(raw);
            let time = anchor + (raw - anchor + DAY / 2).rem_euclid(DAY) - DAY / 2;
            if lane.finished.is_some_and(|last| time <= last) {
                lane.latest = None;
                return;
            }
            self.reference = Some(anchor.max(time));
            if lane.pending.len() >= 32 && !lane.pending.contains_key(&time) {
                return;
            }
            lane.latest = Some(time);
            let ep = lane.pending.entry(time).or_insert_with(|| Epoch {
                first: now,
                ..Default::default()
            });
            ep.gsa |= lane
                .preceding_gsa
                .take()
                .is_some_and(|t| now.saturating_sub(t) < WAIT);
            if pos.reports_altitude {
                ep.gga = Some(pos);
            } else {
                ep.rmc = Some(pos);
                ep.vector = nmea::decode_nmea_ground_vector(buf).map(|v| ConnextGroundVector {
                    received_ms: Some(now),
                    ..v
                });
            }
        }
        self.emit_ready(now, out);
    }

    pub(super) fn drain(&mut self, now: u64, out: &mut Vec<ConnextEvent>) {
        self.now = self.now.max(now);
        self.flush_bare(now, out);
        self.emit_ready(now, out);
    }

    fn emit_ready(&mut self, now: u64, out: &mut Vec<ConnextEvent>) {
        if self
            .streak
            .back()
            .is_some_and(|t| now.saturating_sub(*t) >= 1500)
        {
            self.active = false;
            self.streak.clear();
        }
        for fast in [true, false] {
            let (lane, twin) = if fast {
                (&mut self.fast, &self.slow)
            } else {
                (&mut self.slow, &self.fast)
            };
            while let Some((&time, ep)) = lane.pending.first_key_value() {
                let complete = ep.complete();
                if !complete && now.saturating_sub(ep.first) < WAIT {
                    if !lane.pending.values().any(Epoch::complete) {
                        break;
                    }
                    lane.pending.pop_first();
                    continue;
                }
                let Some((_, mut ep)) = lane.pending.pop_first() else {
                    break;
                };
                lane.finished = Some(time);
                if fast && complete {
                    while self.streak.len() >= 3
                        || self
                            .streak
                            .front()
                            .is_some_and(|t| now.saturating_sub(*t) > 2000)
                    {
                        self.streak.pop_front();
                    }
                    self.streak.push_back(now);
                    self.active |= self.streak.len() == 3;
                }
                // Keep advancing on newer slow fixes even in the fast-loss grace period.
                if (fast && !self.active) || self.emitted.is_some_and(|t| time <= t) {
                    continue;
                }
                // A twin can fill missing fields, but cannot qualify a high-rate epoch.
                if let Some(other) = twin.pending.get(&time) {
                    ep.gga = ep.gga.or(other.gga);
                    ep.rmc = ep.rmc.or(other.rmc);
                    ep.vector = ep.vector.or(other.vector);
                }
                if let Some(v) = ep.vector
                    && ep.rmc.is_some_and(|p| p.fix_valid)
                {
                    self.motion_without_track = (!v.fix_valid && v.speed_kt > 30.).then_some(now);
                }
                self.emitted = Some(time);
                ep.emit(out);
            }
        }
    }
}

impl super::ConnextIngestor {
    /// Release expired fixes on the render clock without advancing the poll timer.
    pub fn due_gps(&mut self, now_ms: u64) -> super::ConnextBatch {
        let mut batch = super::ConnextBatch::default();
        self.gps.drain(now_ms, &mut batch.events);
        batch
    }

    /// Close the probe gate on fast motion even during the epoch join window.
    pub fn pending_high_speed(&self) -> bool {
        self.gps
            .motion_without_track
            .is_some_and(|t| self.gps.now.saturating_sub(t) < 2500)
            || self.gps.fragments.values().any(|(buf, _)| {
                nmea::decode_nmea_ground_vector(buf).is_some_and(|v| v.speed_kt > 30.)
            })
            || self
                .gps
                .slow
                .pending
                .values()
                .chain(self.gps.fast.pending.values())
                .any(|ep| ep.vector.is_some_and(|v| v.speed_kt > 30.))
    }
}
