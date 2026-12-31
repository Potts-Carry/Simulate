//! Inspect APDUs, including raw products the live weather decoder does not display.
mod archive;
use crate::{
    catalog::Book,
    position::{Fix, distance, valid},
};
use flightdeck_link::fisb::{
    self, FisBProductTime,
    dlac::decode_product_413_reports,
    twgo::{TwgoDecodedItem, decode_twgo_product},
};
use serde_json::Value;
use std::collections::BTreeMap;
use time::{Date, OffsetDateTime};

fn product(id: u16) -> &'static str {
    match id {
        8 => "NOTAM",
        11 => "AIRMET",
        12 => "SIGMET",
        13 => "SUA?",
        14 => "G-AIRMET",
        15 => "CWA",
        63 => "regional NEXRAD",
        64 => "CONUS NEXRAD",
        70 => "icing?",
        71 => "icing?",
        84 => "cloud tops?",
        90 | 91 => "turbulence?",
        103 => "lightning?",
        413 => "text",
        _ => "unknown?",
    }
}

#[derive(Default)]
pub(crate) struct Weather {
    counts: BTreeMap<u16, (u64, String)>,
    bad: bool,
    files: BTreeMap<(u16, u16, u64), File>,
}
struct File {
    length: u16,
    time: FisBProductTime,
    parts: BTreeMap<u16, Vec<u8>>,
}
// Calendar stamps omit the year. Resolve the closest year at rollover.
// A time without a calendar day only establishes a lower bound on age.
fn age(receive: i64, t: FisBProductTime) -> Option<(i64, bool)> {
    let now = OffsetDateTime::from_unix_timestamp(receive).ok()?;
    let stamp = |date: Date| {
        Some(
            date.with_hms(t.hour, t.minute, t.second.unwrap_or_default())
                .ok()?
                .assume_utc()
                .unix_timestamp(),
        )
    };
    match (t.month, t.day) {
        (Some(m), Some(d)) => {
            let month = m.try_into().ok()?;
            let delta = (-1..=1)
                .filter_map(|offset| {
                    let date = Date::from_calendar_date(now.year() + offset, month, d).ok()?;
                    Some(receive - stamp(date)?)
                })
                .min_by_key(|dt| dt.unsigned_abs())?;
            Some((delta, false))
        }
        (None, None) => {
            let dt = receive - stamp(now.date())?;
            Some((
                if dt < -300 {
                    dt.rem_euclid(86400)
                } else {
                    dt.max(0)
                },
                true,
            ))
        }
        _ => None,
    }
}
#[derive(Clone, Default)]
pub(crate) struct Ages {
    dated: Option<(i64, i64)>,
    ambiguous: Option<i64>,
}
impl Ages {
    fn add(&mut self, dt: i64, ambiguous: bool) {
        if ambiguous {
            self.ambiguous = Some(dt.min(self.ambiguous.unwrap_or(dt)));
        } else {
            let dt = dt.max(0);
            let (a, b) = self.dated.get_or_insert((dt, dt));
            *a = (*a).min(dt);
            *b = (*b).max(dt);
        }
    }
    pub fn describe(&self, id: u16) -> String {
        let mut ranges = Vec::new();
        if let Some((a, b)) = self.dated {
            ranges.push(format!("{a}–{b} s"));
        }
        if let Some(low) = self.ambiguous {
            ranges.push(format!("≥{low} s (day unknown)"));
        }
        format!("{id} {} {}", product(id), ranges.join(", "))
    }
}

impl Weather {
    pub fn uplink(&mut self, data: &[u8], fix: Option<Fix>, utc: Option<i64>, book: &mut Book) {
        let Some((&count, frames)) = data.split_first() else {
            return;
        };
        if frames.len() != usize::from(count) * 432 {
            self.bad = true;
            return;
        }
        for frame in frames.as_chunks::<432>().0 {
            if frame.get(6).is_none_or(|x| x & 32 == 0) {
                continue;
            }
            let Some(header) = frame.get(..8) else {
                continue;
            };
            let station = fisb::decode_station_position(header);
            let located = fix.filter(|_| {
                header.get(5).is_some_and(|x| x & 1 != 0) && valid(station.0, station.1)
            });
            let distance_info = located.map(|f| {
                let nm = distance(f.lat, f.lon, station.0, station.1);
                let Some(ft) = f.ft else {
                    return format!("height unknown, {nm:.1} NM");
                };
                let info = format!("{ft:.0} ft MSL, {nm:.1} NM");
                book.add(
                    "fisb-reception",
                    1,
                    nm <= 250.,
                    info.clone(),
                    "approximate spherical distance",
                );
                info
            });
            let key = u64::from_be_bytes(header.try_into().unwrap_or_default()) >> 17;
            let mut bytes = frame.get(8..).unwrap_or_default();
            while let [a, b, rest @ ..] = bytes {
                let n = usize::from(*a) * 2 + usize::from(*b >> 7);
                if n == 0 && b & 15 == 0 {
                    break;
                }
                let Some((body, tail)) = rest.split_at_checked(n) else {
                    self.bad = true;
                    break;
                };
                bytes = tail;
                if b & 15 == 0 {
                    self.apdu(body, key, distance_info.as_deref(), utc, book);
                }
            }
        }
    }
    fn apdu(
        &mut self,
        data: &[u8],
        station: u64,
        info: Option<&str>,
        utc: Option<i64>,
        book: &mut Book,
    ) {
        let Some(h) = fisb::parse_apdu_header(data) else {
            self.bad = true;
            return;
        };
        let id = h.product_id;
        book.stat("fisb-products");
        let c = self
            .counts
            .entry(id)
            .or_insert_with(|| (0, info.unwrap_or("height or range unknown").to_owned()));
        c.0 = c.0.wrapping_add(1);
        if let Some((dt, ambiguous)) = utc.and_then(|t| age(t, h.time)) {
            let s = book.stat("fisb-age");
            s.observe(1);
            s.uncertainty =
                "minute stamps rounded to 59 s, undated times may be whole days older".into();
            if dt < -300 {
                s.conflicts = s.conflicts.saturating_add(1);
                s.why.get_or_insert_with(|| {
                    format!("{} {} s in the future", product(id), dt.unsigned_abs())
                });
            } else {
                book.ages.entry(id).or_default().add(dt, ambiguous);
            }
        }
        let payload = data.get(h.payload_offset..).unwrap_or_default();
        self.segment(h, station, payload, utc, book);
    }

    fn segment(
        &mut self,
        h: fisb::ParsedApduHeader,
        station: u64,
        payload: &[u8],
        utc: Option<i64>,
        book: &mut Book,
    ) {
        let id = h.product_id;
        let Some((file, len, index)) = h.segmentation else {
            decode(id, payload, utc, book);
            return;
        };
        let key = (id, file, station);
        if len < 2 || index == 0 || index > len || payload.is_empty() {
            book.add(
                "fisb-segments",
                1,
                false,
                "invalid segment header".into(),
                "exact",
            );
            return;
        }
        if self.files.len() >= 64 && !self.files.contains_key(&key) {
            book.overflow = true;
            return;
        }
        let entry = self.files.entry(key).or_insert_with(|| File {
            length: len,
            time: h.time,
            parts: BTreeMap::new(),
        });
        if entry.length != len || entry.time != h.time {
            self.files.remove(&key);
            return;
        }
        if let Some(old) = entry.parts.insert(index, payload.to_vec())
            && old != payload
        {
            book.add(
                "fisb-segments",
                1,
                false,
                "conflicting duplicate".into(),
                "byte comparison",
            );
            self.files.remove(&key);
            return;
        }
        if entry.parts.len() == usize::from(len)
            && let Some(done) = self.files.remove(&key)
        {
            let buf = done.parts.into_values().flatten().collect::<Vec<_>>();
            if let Some(ok) = decode(id, &buf, utc, book) {
                book.add(
                    "fisb-segments",
                    1,
                    ok,
                    format!("product {id}, {len} parts, decoded {ok}"),
                    "all segment numbers",
                );
            }
        }
    }
    pub fn finish(self, book: &mut Book) {
        if !self.counts.is_empty() {
            let list = self
                .counts
                .iter()
                .map(|(id, (n, info))| format!("{id} {} ×{n} first {info}", product(*id)))
                .collect::<Vec<_>>()
                .join(", ");
            let n = self
                .counts
                .keys()
                .filter(|id| !product(**id).ends_with('?'))
                .count();
            let s = book.stats.entry("fisb-products").or_default();
            s.have = s.have.max(n as u64);
            s.record(
                0,
                !self.bad,
                if self.bad {
                    format!("malformed frame, {list}")
                } else {
                    list
                },
                "APDUs, ? unverified",
            );
        }
        if !self.files.is_empty() && book.stat("fisb-segments").why.is_none() {
            book.stat("fisb-segments").pending = Some("complete segmented files".into());
        }
    }
}

fn decode(id: u16, payload: &[u8], utc: Option<i64>, book: &mut Book) -> Option<bool> {
    match id {
        413 => {
            let mut decoded = false;
            for report in decode_product_413_reports(payload) {
                let (Some(station), Some(issue)) = (report.location, report.issue_time) else {
                    continue;
                };
                if !matches!(
                    report.report_type.as_deref(),
                    Some("METAR" | "SPECI" | "TAF" | "PIREP" | "WINDS")
                ) || report.text.is_empty()
                {
                    continue;
                }
                decoded = true;
                if !matches!(report.report_type.as_deref(), Some("METAR" | "SPECI")) {
                    continue;
                }
                book.request(&station, utc);
                if let Some(v) = book.reference("metar.json", utc, |r| {
                    text(r, "station") == Some(&station) && text(r, "issue") == Some(&issue)
                }) && let Some(reference) = text(v, "text")
                {
                    let ok = archive::equal_text(reference, &report.text);
                    book.add(
                        "fisb-text",
                        1,
                        ok,
                        format!("weather text matches {ok}"),
                        "normalized spacing and final terminator",
                    );
                }
            }
            Some(decoded)
        }
        8 | 11 | 12 | 14 | 15 => {
            let items = decode_twgo_product(id, payload);
            for item in &items {
                archive::compare(id, item, utc, book);
            }
            Some(!items.is_empty())
        }
        63 | 64 => radar(id, payload, utc, book),
        _ => None,
    }
}
pub(crate) fn text<'a>(row: &'a Value, key: &str) -> Option<&'a str> {
    row.get(key)?.as_str()
}

fn radar(id: u16, payload: &[u8], utc: Option<i64>, book: &mut Book) -> Option<bool> {
    let [a, b, c, runs @ ..] = payload else {
        return Some(false);
    };
    if a & 128 == 0 {
        return None;
    }
    let number = (u32::from(a & 15) << 16) | (u32::from(*b) << 8) | u32::from(*c);
    let mut bins = Vec::with_capacity(128);
    for byte in runs {
        bins.extend(std::iter::repeat_n(byte & 7, usize::from(byte >> 3) + 1));
        if bins.len() > 128 {
            break;
        }
    }
    if let Some(reference) = book
        .reference("radar.json", utc, |v| {
            v.get("product").and_then(Value::as_u64) == Some(id.into())
                && v.get("block").and_then(Value::as_u64) == Some(number.into())
        })
        .and_then(|v| v.get("bins")?.as_array())
        .filter(|v| v.len() == 128)
    {
        let ok = bins.len() == 128
            && bins
                .iter()
                .zip(reference)
                .all(|(a, b)| Some(u64::from(*a)) == b.as_u64());
        book.add(
            "fisb-radar",
            1,
            ok,
            format!("{} bins, match {ok}", bins.len()),
            "exact RLE expansion",
        );
    }
    Some(bins.len() == 128)
}
