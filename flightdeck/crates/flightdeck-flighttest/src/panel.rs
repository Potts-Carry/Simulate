use crate::{
    catalog::Book,
    position::{Fix, distance, sentence, valid},
    weather::text,
};
use flightdeck_link::connext::{
    codec::parse_device_fields,
    nmea::{self, EpochMonitor},
};
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct Panel {
    epoch: EpochMonitor,
    first: Option<u64>,
    fast: Option<(i64, u64)>,
    missing: u64,
    delay: u64,
    active: bool,
    gaps: u64,
    fallback: u64,
    slow: Option<String>,
    rapid: Option<String>,
    twins: u64,
    fixes: u64,
    navigator: bool,
    pub attitude: bool,
    inventory: Option<Vec<u8>>,
    changes: BTreeSet<usize>,
    compares: u64,
    status: BTreeSet<u8>,
    lengths: BTreeSet<usize>,
    layout: BTreeSet<String>,
    pub lock: bool,
    pub background: bool,
    pub lost: u64,
    pub last: Option<u64>,
    start: Option<u64>,
    silence: u64,
    reconnects: u64,
    breaks: u64,
}
impl Panel {
    pub fn record(&mut self, ms: u64, id: u16, sub: u16, b: &[u8], book: &mut Book) {
        self.start.get_or_insert(ms);
        if let Some(t) = self.last.replace(ms) {
            let dt = ms.saturating_sub(t);
            if dt > 1500 {
                self.breaks = self.breaks.wrapping_add(1);
            }
            self.silence = self.silence.max(dt);
        }
        if sub == 0x2000 || sub == 0 && matches!(id, 0x2201..=0x2203) {
            book.add(
                "silent-channels",
                1,
                b.is_empty(),
                format!("{id:04x}/{sub:04x} {} bytes", b.len()),
                "observed bodies only",
            );
        }
        if sub != 0 {
            return;
        }
        match id {
            0x1000 => {
                self.navigator |= parse_device_fields(b)
                    .get(2)
                    .is_some_and(|s| s.trim() == "GPS 175");
                self.reconnects = self.reconnects.wrapping_add(1);
            }
            0x1003 => {
                if let [value] = b {
                    self.status.insert(*value);
                }
            }
            0x1006 => {
                for row in b.as_chunks::<24>().0 {
                    if self.layout.len() >= 32 {
                        break;
                    }
                    {
                        let [a, b, c, d, rest @ ..] = row;
                        self.layout.insert(format!(
                            "type {} flags {} trailing zeros {}",
                            u16::from_le_bytes([*a, *b]),
                            u16::from_le_bytes([*c, *d]),
                            rest.iter().rev().take_while(|v| **v == 0).count()
                        ));
                        self.navigator |=
                            rest.get(..12).is_some_and(|v| v.starts_with(b"GPS 175\0"));
                    }
                }
            }
            0x1007 | 0x100a if self.layout.len() < 32 => {
                if let Some(byte) = b.last() {
                    self.layout.insert(format!("{id:04x} last {byte:02x}"));
                }
            }
            0x1009 => {
                if let Some(old) = self.inventory.replace(b.to_owned()) {
                    self.compares = self.compares.wrapping_add(1);
                    for i in 0..b.len().max(old.len()) {
                        if b.get(i) != old.get(i) {
                            self.changes.insert(i);
                        }
                    }
                }
            }
            0x2201 => {
                self.lengths.insert(b.len());
            }
            _ => {}
        }
    }
    pub fn gps(&mut self, ms: u64, src: u8, b: &[u8]) -> Option<f64> {
        let now = self.epoch.observe(ms, src, b);
        for &time in self.epoch.fast_times() {
            self.first.get_or_insert(ms);
            if let Some((last, received)) = self.fast.replace((time, ms)) {
                let delta = time.abs_diff(last);
                let receipt = ms.saturating_sub(received);
                // A recovered panel clock begins a new UTC baseline.
                if time > last && delta.abs_diff(receipt) <= 3000 {
                    let skipped = ((delta + 100) / 200).saturating_sub(1);
                    self.gaps = self.gaps.saturating_add(u64::from(skipped > 0));
                    self.missing = self.missing.saturating_add(skipped);
                    self.delay = self.delay.max(receipt.saturating_sub(delta));
                }
            }
        }
        if now.is_none() && self.active {
            self.fallback = self.fallback.wrapping_add(1);
        }
        self.active = now.is_some();
        let s = sentence(b)?;
        if matches!(src, 0 | 1)
            && let Some(p) = nmea::decode_nmea_position(b)
            && p.reports_altitude
            && p.fix_valid
        {
            self.fixes = self.fixes.wrapping_add(1);
            let time = s.split(',').nth(1)?.parse::<f64>().ok()?.to_string();
            if src == 0 {
                self.slow = Some(time);
            } else {
                self.rapid = Some(time);
            }
            if self.slow == self.rapid {
                self.twins = self.twins.wrapping_add(1);
                self.slow = None;
                self.rapid = None;
            }
        }
        nmea::decode_nmea_ground_vector(b)
            .filter(|v| v.fix_valid)?
            .magnetic_variation_deg_east
    }
    pub fn position(&self, ms: u64, utc: Option<i64>) -> Option<Fix> {
        let (p, v) = self.epoch.position()?;
        (p.fix_valid && valid(p.latitude_deg, p.longitude_deg)).then_some(Fix {
            ms,
            utc,
            lat: p.latitude_deg,
            lon: p.longitude_deg,
            ft: p.altitude_m.map(|m| m / 0.3048),
            speed: v.filter(|v| v.fix_valid).map(|v| v.speed_kt),
        })
    }
    pub fn finish(self, book: &mut Book) {
        if let (Some(a), Some((_, b))) = (self.first, self.fast)
            && self.twins > 0
        {
            book.stat("gps-5hz");
            let sample = GpsCounts {
                ms: b.saturating_sub(a),
                gaps: self.gaps,
                missing: self.missing,
                twins: self.twins,
                fallback: self.fallback,
                delay: self.delay,
            };
            if sample.ms > book.gps.longest.ms {
                book.gps.longest = sample;
            }
        }
        if self.navigator {
            book.add(
                "gps-only-navigator",
                self.fixes,
                !self.attitude,
                format!("{} fixes, AHRS seen {}", self.fixes, self.attitude),
                "sample only",
            );
        }
        if self.compares > 0 && !self.status.is_empty() && !self.lengths.is_empty() {
            book.add(
                "boxes",
                self.compares,
                self.changes.is_empty() && self.status.len() == 1,
                format!(
                    "1009 changed offsets {:?}, 2201 lengths {:?}, 1003 {:?}, {:?}",
                    self.changes, self.lengths, self.status, self.layout
                ),
                "byte offsets only",
            );
        }
        if let (Some(a), Some(b)) = (self.start, self.last) {
            let reconnect = self.reconnects.saturating_sub(1);
            let seen = |v| if v { "seen" } else { "not seen" };
            let end = book.range.map_or(b, |r| r.to_ms);
            let tail = end.saturating_sub(b);
            let longest = self.silence.max(tail);
            let gaps = self.breaks.saturating_add(u64::from(tail > 1500));
            let reconnect = if reconnect == 0 {
                "not seen".into()
            } else {
                reconnect.to_string()
            };
            book.add("link-health",end.saturating_sub(a)/1000,longest<=10000&&self.lost==0,
                format!("{gaps} gaps, {} lost fragments, longest {longest} ms, lock {}, background {}, reconnect {reconnect}",self.lost,seen(self.lock),seen(self.background)),"1.5 s gap threshold");
        }
    }
}

pub(crate) fn traffic(data: &[u8], utc: Option<i64>, book: &mut Book) -> Option<()> {
    if data.first() != Some(&0) || !data.get(1..)?.len().is_multiple_of(31) {
        return None;
    }
    let (own, targets) = nmea::decode_traffic_payload(2, data);
    let own = own?;
    let raw = u16::from_le_bytes(data.get(11..13)?.try_into().ok()?) & 4095;
    if raw == 0 || raw == 4095 {
        return None;
    }
    let pa = i32::from(raw) * 25 - 1000;
    for target in targets {
        let addr = format!("{:06X}", target.address);
        let Some(row) = book.reference("adsb.json", utc, |v| text(v, "address") == Some(&addr))
        else {
            continue;
        };
        let num = |key: &str| row.get(key)?.as_f64();
        let nm = distance(
            target.latitude_deg,
            target.longitude_deg,
            num("lat")?,
            num("lon")?,
        );
        let rel = f64::from(target.pressure_altitude_ft? - pa);
        let own_matches = text(row, "own")? == format!("{:06X}", own.mode_s_code);
        let alert_matches = row.get("alert")?.as_bool()? == target.traffic_alert;
        let height_matches = (rel - num("relative_ft")?).abs() <= 50.
            && (f64::from(pa) - num("own_ft")?).abs() <= 50.;
        let error = if !own_matches {
            Some("own aircraft differs")
        } else if !alert_matches {
            Some("traffic alert differs")
        } else if !height_matches {
            Some("altitude differs")
        } else if nm > 0.2 {
            Some("position differs")
        } else {
            None
        };
        book.identify("traffic-slots", &addr);
        book.add(
            "traffic-slots",
            1,
            error.is_none(),
            format!(
                "{}, relative {rel:.0} ft, position error {nm:.2} NM",
                error.unwrap_or("ownship and traffic match")
            ),
            "50 ft, 0.2 NM",
        );
    }
    Some(())
}

#[derive(Clone, Default)]
struct GpsCounts {
    ms: u64,
    gaps: u64,
    missing: u64,
    twins: u64,
    fallback: u64,
    delay: u64,
}
#[derive(Clone, Default)]
pub(crate) struct GpsTotals {
    longest: GpsCounts,
    combined: GpsCounts,
}
impl GpsTotals {
    pub fn end_flight(&mut self) {
        let s = std::mem::take(&mut self.longest);
        let t = &mut self.combined;
        t.ms = t.ms.saturating_add(s.ms);
        t.gaps = t.gaps.saturating_add(s.gaps);
        t.missing = t.missing.saturating_add(s.missing);
        t.twins = t.twins.saturating_add(s.twins);
        t.fallback = t.fallback.saturating_add(s.fallback);
        t.delay = t.delay.max(s.delay);
    }
    pub fn complete(&self, stat: &mut crate::catalog::Stat) {
        let t = &self.combined;
        if t.ms == 0 {
            return;
        }
        let rate = t.gaps as f64 * 3600000. / t.ms as f64;
        stat.have = t.ms / 1000;
        stat.record(0,rate<=5. && t.fallback==0,format!(
            "{rate:.2} gaps/h, {} missing epochs, {} twins, {} fallbacks, max excess receive delay {} ms",
            t.missing,t.twins,t.fallback,t.delay
        ),"200 ms UTC epochs");
    }
}
