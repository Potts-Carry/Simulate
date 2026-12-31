//! Aggregate observations across recordings, but never infer a transition across a gap.
use super::{Book, FisBProductTime, TwgoDecodedItem as Item};
use crate::{catalog::Stat, inventory::Place};
use flightdeck_link::fisb::{
    Observation,
    twgo::{FisBGraphicalAdvisory, NoticeKind},
};
use std::collections::BTreeMap;

const VARIANTS: &[&str] = &[
    "blank location",
    "nonblank location",
    "label",
    "qualifier",
    "repeated header",
    "multi-record ring",
    "altitude pair",
    "radius",
    "alpha",
    "year offsets",
    "time format 0",
    "time format 1",
    "time format 2",
    "time format 3",
    "empty renewal",
    "amendment",
    "withdrawal",
    "reactivation",
    "outage",
    "frame 14",
    "frame 15",
];

#[derive(Clone, Default)]
pub(crate) struct Fields {
    counts: BTreeMap<String, Count>,
    rejected: BTreeMap<(Option<u16>, &'static str), Count>,
}
#[derive(Clone)]
struct Count {
    n: u64,
    at: u64,
    place: Place,
    intervals: Option<(u64, u64)>,
}
impl Count {
    fn detail(&self) -> String {
        let cadence = self.intervals.map_or_else(String::new, |(min, max)| {
            format!(", interval {min} ms to {max} ms")
        });
        format!("first {} ms at {}{cadence}", self.at, self.place)
    }
}
impl Book {
    fn count(&mut self) -> Count {
        self.stat("fisb-fields");
        Count {
            n: 0,
            at: self.range.map_or(0, |r| r.to_ms),
            place: self.place,
            intervals: None,
        }
    }
    fn hit(&mut self, field: &str) -> &mut Count {
        let first = self.count();
        let c = self.fields.counts.entry(field.to_owned()).or_insert(first);
        c.n = c.n.wrapping_add(1);
        c
    }
    pub(super) fn reject(&mut self, product: Option<u16>, why: &'static str) {
        let first = self.count();
        let c = self.fields.rejected.entry((product, why)).or_insert(first);
        c.n = c.n.wrapping_add(1);
    }
}
impl Fields {
    pub(crate) fn rejected_is_empty(&self) -> bool {
        self.rejected.is_empty()
    }
    pub(crate) fn complete(&self, s: &mut Stat) {
        for &label in VARIANTS {
            if !self.counts.contains_key(label) {
                s.values.push(format!("{label}: not seen"));
            }
        }
        for (name, c) in &self.counts {
            s.values.push(format!("{name}: {}, {}", c.n, c.detail()));
            if VARIANTS.contains(&name.as_str()) {
                s.have = s.have.wrapping_add(1);
            }
        }
        for ((product, why), c) in &self.rejected {
            let id = product.map_or_else(|| "unknown".into(), |p| p.to_string());
            s.values.push(format!(
                "Rejected product {id}, {why}, count {}, {}",
                c.n,
                c.detail()
            ));
        }
    }
}
#[derive(Default)]
pub(super) struct History {
    frames: BTreeMap<(u64, u8), u64>,
    reports: BTreeMap<String, Prior>,
}
#[derive(Default)]
struct Prior {
    text: Option<String>,
    graphics: Option<Vec<FisBGraphicalAdvisory>>,
    withdrawn: Option<(FisBProductTime, i64)>,
}
impl History {
    pub fn field(&mut self, o: Observation, station: u64, book: &mut Book) {
        let name = match o {
            Observation::Information(kind) => {
                let ms = book.range.map_or(0, |r| r.to_ms);
                let c = book.hit(&format!("frame {kind}"));
                if let Some(t) = self.frames.insert((station, kind), ms) {
                    let delta = ms.saturating_sub(t);
                    let (a, b) = c.intervals.get_or_insert((delta, delta));
                    *a = (*a).min(delta);
                    *b = (*b).max(delta);
                }
                return;
            }
            Observation::TimeFormat(n) => {
                book.hit(&format!("time format {n}"));
                return;
            }
            Observation::Location(true) => "blank location",
            Observation::Location(false) => "nonblank location",
            Observation::Label => "label",
            Observation::Qualifier => "qualifier",
            Observation::RepeatedHeader => "repeated header",
            Observation::ContinuedRing => "multi-record ring",
            Observation::AltitudePair => "altitude pair",
            Observation::Years(a, b) => {
                book.hit(&format!("year offsets {a}/{b}"));
                "year offsets"
            }
            Observation::Prism(a, b, alpha) => {
                book.hit(&format!("radius raw {a}/{b}"));
                book.hit(&format!("alpha {alpha}"));
                book.hit("radius");
                "alpha"
            }
            _ => return,
        };
        book.hit(name);
    }
    pub fn items(
        &mut self,
        items: &[Item],
        time: FisBProductTime,
        utc: Option<i64>,
        book: &mut Book,
    ) {
        let mut shapes: BTreeMap<&str, Vec<FisBGraphicalAdvisory>> = BTreeMap::new();
        for item in items {
            match item {
                Item::Text {
                    report_id,
                    text,
                    key,
                    product_id,
                } => {
                    if text.is_empty() {
                        book.hit("empty renewal");
                        continue;
                    }
                    if *product_id == 8 && key.classify(text) == NoticeKind::Outage {
                        book.hit("outage");
                    }
                    let prior = self.reports.entry(report_id.clone()).or_default();
                    if prior.active(time, book)
                        && prior
                            .text
                            .replace(text.clone())
                            .is_some_and(|old| old != *text)
                    {
                        book.hit("amendment");
                    }
                }
                Item::Graphical(g) if g.cancelled => {
                    book.hit("withdrawal");
                    self.reports.insert(
                        g.advisory_id.clone(),
                        Prior {
                            withdrawn: Some((time, utc.unwrap_or_default())),
                            ..Prior::default()
                        },
                    );
                }
                Item::Graphical(g) => shapes.entry(&g.advisory_id).or_default().push(g.clone()),
            }
        }
        for (id, group) in shapes {
            let prior = self.reports.entry(id.into()).or_default();
            if prior.active(time, book) {
                if prior.graphics.as_ref().is_some_and(|old| *old != group) {
                    book.hit("amendment");
                }
                prior.graphics = Some(group);
            }
        }
    }
}
impl Prior {
    fn active(&mut self, time: FisBProductTime, book: &mut Book) -> bool {
        if let Some((old, utc)) = self.withdrawn {
            if !time.later_than_withdrawal(old, utc) {
                book.hit("active copy without a later header");
                return false;
            }
            self.withdrawn = None;
            book.hit("reactivation");
        }
        true
    }
}
