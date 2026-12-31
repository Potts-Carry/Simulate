//! Session-local FIS-B report state. Never insert a receiver withdrawal in the
//! internet tombstone table, or persist a partial report as an official notice.
mod comparison;
mod history;
mod projection;
mod status;
use super::FlightDeckSession;
use flightbag_core::{AltitudeDatum, VerticalLimit};
use flightdeck_link::fisb::{
    FisBDecodedEvent as Event, FisBProductTime, FisBUplinkDecoder,
    twgo::{
        FisBAltitudeDatum, FisBGraphicalAdvisory as Graphic, NoticeKind, ReportKey,
        TwgoDecodedItem as Item,
    },
};
use flightdeck_map::airspace::tfr::BroadcastArea;
use history::Versions;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Restrictions {
    reports: BTreeMap<ReportKey, Report>,
    local: u64,
    fdc: u64,
    revision: u64,
}

#[derive(Default)]
struct Report {
    withdrawal: Option<Withdrawal>,
    text: Versions<String>,
    shapes: Versions<Vec<Graphic>>,
    kind: Option<NoticeKind>,
    changed: bool,
    received: Option<i64>,
    bands: Vec<BroadcastArea>,
}

// Keep the cut-off after reactivation so a delayed other half cannot join it.
struct Withdrawal {
    header: FisBProductTime,
    received: i64,
}

impl FlightDeckSession {
    /// Changes only when a restriction is added, updated or withdrawn.
    #[must_use]
    pub const fn fisb_revision(&self) -> u64 {
        self.restrictions.revision
    }

    pub(super) fn receive_fisb(&mut self, uplink: &[u8], utc: i64, ms: u64) {
        if !self.planet.is_earth_wgs84() {
            return;
        }
        let events = self.fisb.ingest_uplink_at(uplink, utc);
        self.seed_fisb_station_positions(&events);
        self.barometer.reports.fisb(&events, &self.navdata, utc, ms);
        for event in &events {
            if let Event::Twgo {
                product_id: 8,
                items,
                time,
                ..
            } = event
            {
                self.restrictions.ingest(items, *time, utc, &mut self.fisb);
                continue;
            }
            let (id, count) = match event {
                Event::RadarBlock { .. } => continue,
                Event::TextReports {
                    product_id,
                    reports,
                    ..
                } => (*product_id, reports.len()),
                Event::Twgo {
                    product_id, items, ..
                } => (*product_id, items.len()),
            };
            let unknown = self.airmass.fisb_unknown_time_drops();
            let accepted = self
                .airmass
                .ingest_fisb_events(std::slice::from_ref(event), utc, ms);
            let missing = self.airmass.fisb_unknown_time_drops().wrapping_sub(unknown) as usize;
            for _ in 0..missing {
                self.fisb.reject(id, "Missing advisory validity");
            }
            let text = if let Event::Twgo { items, .. } = event {
                items
                    .iter()
                    .filter(|item| matches!(item, Item::Text { .. }))
                    .count()
            } else {
                0
            };
            for _ in 0..text {
                self.fisb.reject(id, "Advisory text not mapped");
            }
            for _ in (accepted as usize + missing + text)..count {
                self.fisb
                    .reject(id, "Weather report unsupported or rejected");
            }
        }
    }
}

impl Restrictions {
    fn ingest(
        &mut self,
        items: &[Item],
        header: FisBProductTime,
        utc: i64,
        decoder: &mut FisBUplinkDecoder,
    ) {
        let mut graphics: BTreeMap<&ReportKey, Vec<Graphic>> = BTreeMap::new();
        for item in items {
            let (key, update) = match item {
                Item::Graphical(g) if g.cancelled => (&g.key, Update::Cancel),
                Item::Graphical(g) => {
                    graphics.entry(&g.key).or_default().push(g.clone());
                    continue;
                }
                Item::Text { key, text, .. } => {
                    let kind = key.classify(text);
                    match kind {
                        NoticeKind::Local => self.local = self.local.wrapping_add(1),
                        NoticeKind::Fdc => self.fdc = self.fdc.wrapping_add(1),
                        NoticeKind::Other => decoder.reject(8, "Unknown NOTAM type"),
                        _ => (),
                    }
                    (key, Update::Text(kind, text))
                }
            };
            self.apply(key, update, header, utc, decoder);
        }
        for (key, parts) in graphics {
            self.apply(key, Update::Shapes(parts), header, utc, decoder);
        }
    }

    fn apply(
        &mut self,
        key: &ReportKey,
        update: Update<'_>,
        header: FisBProductTime,
        utc: i64,
        decoder: &mut FisBUplinkDecoder,
    ) {
        if self.reports.len() >= 4096 && !self.reports.contains_key(key) {
            decoder.reject(8, "Report limit");
            return;
        }
        let report = self.reports.entry(key.clone()).or_default();
        let before = report.live(utc);
        match report.update(key, update, header, utc) {
            Ok(true) if before || report.live(utc) => self.revision = self.revision.wrapping_add(1),
            Ok(_) => (),
            Err(reason) => decoder.reject(8, reason),
        }
    }
}

enum Update<'a> {
    Cancel,
    Text(NoticeKind, &'a str),
    Shapes(Vec<Graphic>),
}

impl Report {
    fn update(
        &mut self,
        key: &ReportKey,
        update: Update<'_>,
        header: FisBProductTime,
        utc: i64,
    ) -> Result<bool, &'static str> {
        if let Some(w) = &self.withdrawal {
            if matches!(update, Update::Cancel) && w.header == header {
                return Ok(false);
            }
            if !header.later_than_withdrawal(w.header, w.received) {
                return Err("Cancelled report");
            }
        }
        let silent = self.silent(utc);
        let changed = match update {
            Update::Cancel => {
                *self = Self {
                    withdrawal: Some(Withdrawal {
                        header,
                        received: utc,
                    }),
                    ..Self::default()
                };
                return Ok(true);
            }
            Update::Text(NoticeKind::Renewal, _) => false,
            Update::Text(kind, value) => {
                let amendment = self.text.current().is_some() && !self.bands.is_empty();
                let changed = self.text.replace(header, value.to_owned())?;
                self.kind = Some(kind);
                self.changed |= amendment && changed;
                changed
            }
            Update::Shapes(parts) => {
                let changed = self.shapes.replace(header, parts)?;
                if changed && let Some(shapes) = self.shapes.current() {
                    self.bands = shapes.iter().map(|g| band(g, utc)).collect();
                    if self.kind.is_none() {
                        self.kind = Some(if key.provisional_tfr() {
                            NoticeKind::Tfr
                        } else {
                            NoticeKind::Other
                        });
                    }
                }
                changed | std::mem::take(&mut self.changed)
            }
        };
        self.received = (utc > 0).then_some(utc);
        Ok(changed || silent)
    }

    fn age(&self, now: i64) -> Option<i64> {
        self.received
            .and_then(|s| now.checked_sub(s))
            .filter(|s| *s >= 0)
    }
    fn open_ended(&self) -> bool {
        self.bands.is_empty() || self.bands.iter().any(|b| b.end.is_none())
    }
    fn silent(&self, now: i64) -> bool {
        self.open_ended() && self.age(now).is_some_and(|age| age >= 3600)
    }
    fn silence_change(&self, now: i64) -> Option<i64> {
        if !self.open_ended() {
            return None;
        }
        let elapsed = self.age(now)?;
        let delay = if elapsed < 3600 {
            3600 - elapsed
        } else {
            60 - elapsed % 60
        };
        now.checked_add(delay)
    }
}

fn band(g: &Graphic, anchor: i64) -> BroadcastArea {
    let datum = match g.datum {
        FisBAltitudeDatum::AboveGroundLevel => AltitudeDatum::Agl,
        FisBAltitudeDatum::MeanSeaLevel => AltitudeDatum::Msl,
    };
    let limit = |ft: u32| VerticalLimit {
        datum,
        value_ft: ft as i32,
        exclusive: false,
    };
    let (start, end) = g.tfr_window(anchor);
    BroadcastArea::new(
        g.positions.iter().map(|&(lat, lon)| [lon, lat]).collect(),
        limit(g.base_ft),
        limit(g.top_ft),
        start,
        end,
    )
}

impl Report {
    fn live(&self, now: i64) -> bool {
        self.kind == Some(NoticeKind::Tfr)
            && (self.bands.is_empty() || self.visible(now).next().is_some())
    }
    fn visible(&self, now: i64) -> impl Iterator<Item = (usize, &BroadcastArea)> {
        self.bands
            .iter()
            .enumerate()
            .filter(move |(_, b)| b.end.is_none_or(|t| t > now))
    }
    fn fdc(&self) -> Option<&str> {
        let mut words = self.text.current()?.split_whitespace();
        let marker = words.find(|w| matches!(*w, "!FDC" | "FDC" | "NOTAM-TFR"))?;
        let first = words.next()?;
        let id = if marker == "NOTAM-TFR" && matches!(first, "!FDC" | "FDC") {
            words.next()?
        } else {
            first
        };
        matches!(id.as_bytes(),[b'0'..=b'9',b'/',digits @ ..] if digits.len()==4 && digits.iter().all(u8::is_ascii_digit)).then_some(id)
    }
}
