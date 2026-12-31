//! Inspect APDUs, including raw products the live weather decoder does not display.
mod archive;
pub(crate) mod fields;
use crate::{
    catalog::Book,
    position::{Fix, distance, valid},
};
use flightdeck_link::fisb::{
    self, FisBDecodedEvent as Event, FisBProductTime, FisBUplinkDecoder, Observation,
    twgo::TwgoDecodedItem,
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
    decoder: FisBUplinkDecoder,
    history: fields::History,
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
    pub fn uplink(
        &mut self,
        air: bool,
        data: &[u8],
        fix: Option<Fix>,
        utc: Option<i64>,
        book: &mut Book,
    ) {
        let frames = flightdeck_link::connext::framing::decode_fisb_uplinks(data);
        if frames.is_empty()
            || data.len() != 1 + 432 * frames.len()
            || !data
                .first()
                .is_some_and(|v| usize::from(*v) == frames.len())
        {
            book.reject(None, "Incomplete weather uplink");
            self.bad |= air;
        }
        for frame in frames {
            let Some(header) = frame.get(..8) else {
                continue;
            };
            let station = fisb::decode_station_position(header);
            let located = fix
                .filter(|_| air && header.get(6).is_some_and(|v| v & 32 != 0))
                .filter(|_| {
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

            let (events, observations) = self
                .decoder
                .inspect_uplink_at(&frame, utc.unwrap_or_default());
            for o in observations {
                self.observe(o, key, air, distance_info.as_deref(), utc, book);
            }
            for event in events {
                if let Event::Twgo { items, time, .. } = &event {
                    self.history.items(items, *time, utc, book);
                }
                if air {
                    compare(event, utc, book);
                }
            }
        }
    }
    fn observe(
        &mut self,
        o: Observation,
        station: u64,
        air: bool,
        info: Option<&str>,
        utc: Option<i64>,
        book: &mut Book,
    ) {
        match o {
            Observation::Header(id, time) if air => self.header(id, time, info, utc, book),
            Observation::Rejected(id, why) => {
                book.reject(id, why);
                if air && matches!(why, "Truncated information frame" | "Invalid header") {
                    self.bad = true;
                }
                if air && matches!(why, "Invalid segment" | "Conflicting segment") {
                    book.add("fisb-segments", 1, false, why.into(), "segment comparison");
                }
            }
            Observation::Assembled(id, len, ok) if air && !product(id).ends_with('?') => {
                book.add(
                    "fisb-segments",
                    1,
                    ok,
                    format!("product {id}, {len} parts, decoded {ok}"),
                    "all segment numbers",
                );
            }
            Observation::Radar(id, body) => {
                let valid = radar(id, &body, utc, air, book);
                if valid == Some(false) {
                    book.reject(Some(id), "Invalid radar bin count");
                }
            }
            other => self.history.field(other, station, book),
        }
    }
    fn header(
        &mut self,
        id: u16,
        time: FisBProductTime,
        info: Option<&str>,
        utc: Option<i64>,
        book: &mut Book,
    ) {
        book.stat("fisb-products");
        let c = self
            .counts
            .entry(id)
            .or_insert_with(|| (0, info.unwrap_or("height or range unknown").to_owned()));
        c.0 = c.0.wrapping_add(1);
        if let Some((dt, ambiguous)) = utc.and_then(|t| age(t, time)) {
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
        if self.counts.keys().any(|&id| self.decoder.pending(id) > 0)
            && book.stat("fisb-segments").why.is_none()
        {
            book.stat("fisb-segments").pending = Some("complete segmented files".into());
        }
    }
}

fn compare(event: Event, utc: Option<i64>, book: &mut Book) {
    match event {
        Event::TextReports { reports, .. } => {
            for report in reports {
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
                if !matches!(report.report_type.as_deref(), Some("METAR" | "SPECI")) {
                    continue;
                }
                book.session.received("fisb-text");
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
        }
        Event::Twgo {
            product_id: id,
            items,
            ..
        } => {
            for item in &items {
                archive::compare(id, item, utc, book);
            }
        }
        Event::RadarBlock { .. } => {}
    }
}
pub(crate) fn text<'a>(row: &'a Value, key: &str) -> Option<&'a str> {
    row.get(key)?.as_str()
}

fn radar(id: u16, payload: &[u8], utc: Option<i64>, air: bool, book: &mut Book) -> Option<bool> {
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
    if !air {
        return Some(bins.len() == 128);
    }
    book.session.received("fisb-radar");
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
