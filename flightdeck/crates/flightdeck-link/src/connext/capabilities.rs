//! Connection-scoped CAPS tuples, subscription and recent receive rates.
use super::reception::{Activity, Report};
use super::{ConnextIngestor, encode_control_record};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const FAST: [u16; 3] = [0x2001, 0x2003, 0x2005];
const FEATURES: [u16; 19] = [
    0x1000, 0x1003, 0x1006, 0x1009, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2010, 0x2100,
    0x2110, 0x2200, 0x2201, 0x2202, 0x2203, 0x3002, 0x3010,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Channel(u16, u16);

/// Unique little-endian (service/source, subtype) tuples. Reject malformed lists as a unit.
#[derive(Clone, Debug, Default)]
pub struct Capabilities(BTreeMap<Channel, Activity>);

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
            if caps.0.insert(key, Activity::default()).is_some() {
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

    pub(super) fn retain_rates(&mut self, old: &Self, now: u64) {
        for (key, activity) in &mut self.0 {
            activity.since = now;
            if let Some(previous) = old.0.get(key) {
                activity.clone_from(previous);
            }
        }
    }

    pub(super) fn note(&mut self, id: u16, sub: u16, ms: u64, report: Report) -> Report {
        if let Some(a) = self.0.get_mut(&Channel(id, sub)) {
            a.note(ms, report)
        } else {
            report
        }
    }

    fn status(&self, now: u64) -> Value {
        let mut features = serde_json::Map::new();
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
            features.entry(name).or_insert_with(|| {
                let mut row = self.0.get(&key).map_or_else(
                    || json!({"state":"not_offered","detail":"Not offered"}),
                    |a| a.status(now),
                );
                if self.valid()
                    && let Some(label) = label(key)
                    && let Some(map) = row.as_object_mut()
                {
                    map.insert("label".into(), json!(label));
                }
                row
            });
        }
        Value::Object(features)
    }
}

// Names describe the report, never an inferred capability of a particular model.
fn label(key: Channel) -> Option<&'static str> {
    Some(match key {
        Channel(0x1000, 0) => "Panel information",
        Channel(0x1003, 0) => "Panel status",
        Channel(0x1006, 0) => "Equipment list",
        Channel(0x1009, 0) => "Equipment updates",
        Channel(0x2000, 0) => "GPS position",
        Channel(0x2001, 0) => "GPS position · 5 Hz",
        Channel(0x2002, 0) => "GPS motion",
        Channel(0x2003, 0) => "GPS motion · 5 Hz",
        Channel(0x2004, 0) => "GPS satellites",
        Channel(0x2005, 0) => "GPS satellites · 5 Hz",
        Channel(0x2010, 0) => "GPS status",
        Channel(0x2100, 0) => "Attitude",
        Channel(0x2110, 0) => "Attitude status",
        Channel(0x2200, 0) => "Pressure altitude",
        Channel(0x2201, 0) => "Air data 2201",
        Channel(0x2202, 0) => "Air data 2202",
        Channel(0x2203, 0) => "Air data 2203",
        Channel(0x3002, 0) => "Traffic",
        Channel(0x3010, 0) => "Weather uplinks",
        Channel(0x5002, 4096) => "Panel route",
        Channel(0x5010, 4096) => "Active leg",
        _ => return None,
    })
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
        json!({
            "route_controls": !self.caps.valid() || self.caps.offers(0x5002, 0x1000),
            "equipment": self.equipment(),
            "equipment_status": self.equipment_status(now),
            "issues": self.issues.0,
            "features": self.caps.status(now.max(self.gps.now)),
            "fast": self.gps.active,
            "bad_checksum": self.gps.bad,
            "missing_checksum": self.gps.missing
        })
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
