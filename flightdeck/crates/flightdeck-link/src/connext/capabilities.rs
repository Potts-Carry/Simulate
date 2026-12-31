//! Connection-scoped CAPS tuples, subscription and recent receive rates.
use super::{ConnextIngestor, encode_control_record};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

const FAST: [u16; 3] = [0x2001, 0x2003, 0x2005];
const FEATURES: [u16; 19] = [
    0x1000, 0x1003, 0x1006, 0x1009, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2010, 0x2100,
    0x2110, 0x2200, 0x2201, 0x2202, 0x2203, 0x3002, 0x3010,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Channel(u16, u16);

/// Unique little-endian (service/source, subtype) tuples. Reject malformed lists as a unit.
#[derive(Clone, Debug, Default)]
pub struct Capabilities(BTreeMap<Channel, VecDeque<u64>>);

impl Capabilities {
    /// Decode the count-free CAPS record, bounded to 256 channels.
    pub fn parse(body: &[u8]) -> Option<Self> {
        let (items, tail) = body.as_chunks::<4>();
        if !tail.is_empty() || !(8..=256).contains(&items.len()) {
            return None;
        }
        let mut caps = Self::default();
        for &[a, b, c, d] in items {
            let key = Channel(u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
            if caps.0.insert(key, VecDeque::new()).is_some() {
                return None;
            }
        }
        Some(caps)
    }

    pub(super) fn valid(&self) -> bool {
        !self.0.is_empty()
    }

    /// Whether a particular tuple was explicitly offered.
    pub fn offers(&self, id: u16, sub: u16) -> bool {
        self.0.contains_key(&Channel(id, sub))
    }

    /// All three high-rate GNSS channels must be offered at subtype zero.
    pub fn fast_gps(&self) -> bool {
        FAST.iter().all(|id| self.offers(*id, 0))
    }

    pub(super) fn retain_rates(&mut self, old: &Self) {
        for (key, times) in &mut self.0 {
            if let Some(previous) = old.0.get(key) {
                times.clone_from(previous);
            }
        }
    }

    pub(super) fn note(&mut self, source: u8, service: u8, sub: u16, ms: u64) {
        if let Some(times) = self
            .0
            .get_mut(&Channel(u16::from_le_bytes([source, service]), sub))
        {
            while times.len() >= 128
                || times
                    .front()
                    .is_some_and(|t| ms.saturating_sub(*t) >= 10000)
            {
                times.pop_front();
            }
            times.push_back(ms);
        }
    }

    fn status(&self, now: u64) -> Value {
        let mut features = json!({});
        let known = FEATURES
            .map(|id| Channel(id, 0))
            .into_iter()
            .chain([0x5000, 0x5002, 0x5010, 0x5020].map(|id| Channel(id, 4096)));
        for key in known.chain(self.0.keys().copied()) {
            let name = if key.1 == 0 {
                format!("{:04x}", key.0)
            } else {
                format!("{:04x}/{:04x}", key.0, key.1)
            };
            let Some(map) = features.as_object_mut() else {
                break;
            };
            let state = match self.0.get(&key) {
                None => json!({"state":"not_offered"}),
                Some(times) => rate(times, now),
            };
            map.insert(name, state);
        }
        features
    }
}

fn rate(times: &VecDeque<u64>, now: u64) -> Value {
    let mut recent = times
        .iter()
        .rev()
        .take_while(|t| now.saturating_sub(**t) < 10000);
    let Some(&last) = recent.next() else {
        return json!({"state":"silent"});
    };
    let mut first = last;
    let mut intervals = 0.;
    for &t in recent {
        first = t;
        intervals += 1.;
    }
    let hz = if last > first {
        intervals * 1000. / (last - first) as f64
    } else {
        0.
    };
    json!({"state":"live","age_ms":now.saturating_sub(last),"rate_hz":hz})
}

impl ConnextIngestor {
    /// Most recent valid advertisement or the empty set.
    pub fn capabilities(&self) -> &Capabilities {
        &self.caps
    }

    /// Current position cadence after warm-up and loss hysteresis.
    pub fn fast_gps_active(&self) -> bool {
        self.gps.active
    }

    /// Recent feature activity and NMEA integrity counters.
    pub fn gps_status(&self, now: u64) -> Value {
        json!({"features":self.caps.status(now.max(self.gps.now)),"fast":self.gps.active,
        "bad_checksum":self.gps.bad,"missing_checksum":self.gps.missing})
    }

    pub(super) fn subscribe_fast(&mut self, writes: &mut Vec<Vec<u8>>) {
        if !self.registration_sent || self.fast_sent || !self.caps.fast_gps() {
            return;
        }
        let mut body = vec![0; 4];
        for src in [1, 3, 5] {
            body.extend([0, src, 32, 0, 0, 1, 0, 1, src, 32, 0, 0]);
        }
        writes.push(encode_control_record(&body));
        self.fast_sent = true;
    }
}
