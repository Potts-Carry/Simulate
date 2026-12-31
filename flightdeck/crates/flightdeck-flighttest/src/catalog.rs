use crate::reader::{invalid, limited};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::Path,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/// One independently reviewable hypothesis.
#[derive(Debug, Serialize)]
pub struct Test {
    /// Stable evaluator key.
    pub id: String,
    /// System under examination.
    pub area: String,
    /// Plain-language question.
    pub question: String,
    /// One plain instruction, shared by the app and offline reports.
    pub how: String,
    #[serde(skip)]
    pub(crate) control: Option<(String, String)>,
    /// Observation environment.
    #[serde(rename = "where")]
    pub location: String,
    /// Minimum amount of qualified evidence.
    pub needs: u64,
    /// Evidence units.
    pub unit: String,
    /// Decision limits.
    pub rule: String,
    /// Change a person may review afterwards.
    pub unlocks: String,
    /// Optional offline file, empty if none.
    pub reference: String,
}
pub(crate) fn catalogue() -> io::Result<Vec<Test>> {
    let doc = include_str!("../../../flight-tests/catalog.toml")
        .parse::<toml_edit::DocumentMut>()
        .map_err(|_| invalid("catalogue syntax"))?;
    let tables = doc
        .get("test")
        .and_then(|x| x.as_array_of_tables())
        .ok_or_else(|| invalid("empty catalogue"))?;
    let mut seen = BTreeSet::new();
    tables
        .iter()
        .map(|t| {
            let field = |k: &str| {
                t.get(k)
                    .and_then(|x| x.as_str())
                    .filter(|x| k == "reference" || !x.trim().is_empty())
                    .map(String::from)
                    .ok_or_else(|| invalid(k))
            };
            let id = field("id")?;
            let location = field("where")?;
            if !seen.insert(id.clone())
                || !matches!(location.as_str(), "flight" | "ramp" | "other-aircraft")
            {
                return Err(invalid("duplicate or unknown test"));
            }
            let needs = t
                .get("needs")
                .and_then(|x| x.as_integer())
                .and_then(|v| u64::try_from(v).ok())
                .filter(|v| *v > 0)
                .ok_or_else(|| invalid("needs"))?;
            Ok(Test {
                id,
                area: field("area")?,
                question: field("question")?,
                how: field("how")?,
                control: if location == "ramp" {
                    Some((field("marker")?, field("input")?))
                } else {
                    None
                },
                location,
                needs,
                unit: field("unit")?,
                rule: field("rule")?,
                unlocks: field("unlocks")?,
                reference: field("reference")?,
            })
        })
        .collect()
}

/// Interval on one monotonic flight clock.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Range {
    /// One-based input number.
    pub flight: usize,
    /// GPS source for measurements using position or altitude.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_source: Option<&'static str>,
    /// Start in milliseconds.
    pub from_ms: u64,
    /// End in milliseconds.
    pub to_ms: u64,
}
/// A conservative, human-reviewable decision.
#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Verdict {
    /// Sufficient discriminating evidence.
    Settled {
        /// Observed result.
        value: String,
        /// Resolution or comparison limit.
        uncertainty: String,
    },
    /// Observations violate a stated prediction.
    Contradicted {
        /// Counterexample.
        why: String,
    },
    /// Missing or ambiguous evidence.
    NotEnoughData {
        /// Qualified observations.
        have: u64,
        /// Remaining requirement.
        need: String,
    },
    /// An inventory contains evidence without settling a hypothesis.
    Seen,
    /// No observations. Absence is not established.
    NotSeen,
}
/// One row of the report.
#[derive(Debug, Serialize)]
pub struct Entry {
    /// Section on the session page.
    pub group: String,
    /// Progress or latest reply, ready for display.
    pub progress: String,
    /// Recorded step and input format for ramp questions only.
    pub step: Option<crate::Step>,
    /// Catalogue definition.
    pub test: Test,
    /// Evidence-dependent status.
    pub verdict: Verdict,
    /// Counterexamples, including those observed before the minimum.
    pub conflicts: u64,
    /// Plain description for Receivers.
    pub summary: String,
    /// Intervals used, never spanning gaps.
    pub evidence: Vec<Range>,
    /// Qualified count, duration or distinct items in catalogue units.
    pub have: u64,
    /// First distinct observations, including partial and unknown products.
    pub observations: Vec<String>,
}

/// Combined offline assessment.
#[derive(Serialize)]
pub struct Report {
    /// The first recording contains a completed sweep.
    pub swept: bool,
    /// Integrity and interruptions in input order.
    pub flights: Vec<crate::reader::Flight>,
    /// One row per question in catalogue order.
    pub entries: Vec<Entry>,
    /// Safe station and UTC requests only.
    pub references: Vec<String>,
    /// Number of resolved questions.
    pub settled: usize,
}

#[derive(Clone, Default)]
pub(crate) struct Stat {
    pub have: u64,
    segment: u64,
    best: u64,
    pub why: Option<String>,
    pub conflicts: u64,
    // Keep the strongest continuous set for each flight. A replay of an
    // already matched report must not increase the number of reports.
    ids: BTreeSet<String>,
    segment_ids: BTreeSet<String>,
    best_ids: BTreeSet<String>,
    // Add each class of samples separately before testing the smaller count.
    bins: (u64, u64),
    segment_bins: (u64, u64),
    best_bins: (u64, u64),
    pub pending: Option<String>,
    pub inconclusive: Option<String>,
    pub values: Vec<String>,
    pub notes: Vec<String>,
    pub uncertainty: String,
    pub ranges: Vec<Range>,
}
impl Stat {
    pub fn paired(&mut self, bins: (u64, u64), ok: bool, detail: String, limit: &str) {
        self.segment_bins.0 = self.segment_bins.0.saturating_add(bins.0);
        self.segment_bins.1 = self.segment_bins.1.saturating_add(bins.1);
        self.record(bins.0.min(bins.1), ok, detail, limit);
    }
    pub fn record(&mut self, n: u64, ok: bool, detail: String, limit: &str) {
        self.observe(n);
        if !ok {
            self.conflicts = self.conflicts.saturating_add(1);
            self.why.get_or_insert_with(|| detail.clone());
        }
        if self.values.len() < 32 && !self.values.contains(&detail) {
            self.values.push(detail);
        }
        self.uncertainty = limit.into();
    }
    pub fn observe(&mut self, n: u64) {
        self.segment = self.segment.saturating_add(n);
    }
}
#[derive(Clone, Default)]
pub(crate) struct Book {
    pub stats: BTreeMap<&'static str, Stat>,
    pub ages: BTreeMap<u16, crate::weather::Ages>,
    // One set per continuous interval, only union across different flights.
    pub flight_events: BTreeSet<u8>,
    event_combinations: BTreeSet<u8>,
    pub turns: Vec<crate::attitude::Turn>,
    pub requests: BTreeSet<String>,
    pub files: std::sync::Arc<BTreeMap<String, Vec<Value>>>,
    pub exposure: crate::pressure::Exposure,
    pub gps: crate::panel::GpsTotals,
    pub fields: crate::weather::fields::Fields,
    pub place: crate::inventory::Place,
    pub channels: crate::inventory::Channels,
    pub unknown_holds: BTreeSet<String>,
    pub course_reference: Option<&'static str>,
    pub session: crate::session::Session,
    pub range: Option<Range>,
    pub position: Option<Range>,
    pub overflow: bool,
}
pub(crate) fn utc(text: &str) -> Option<i64> {
    Some(OffsetDateTime::parse(text, &Rfc3339).ok()?.unix_timestamp())
}
impl Book {
    pub fn load(&mut self, tests: &[Test], folder: Option<&Path>) -> io::Result<()> {
        if let Some(root) = folder {
            for test in tests {
                let name = &test.reference;
                if name.is_empty() || self.files.contains_key(name) {
                    continue;
                }
                let file = root.join(name);
                if file.is_file() {
                    std::sync::Arc::make_mut(&mut self.files)
                        .insert(name.clone(), serde_json::from_slice(&limited(&file)?)?);
                }
            }
        }
        Ok(())
    }
    pub fn reference(
        &self,
        file: &str,
        at: Option<i64>,
        matches: impl Fn(&Value) -> bool,
    ) -> Option<&Value> {
        let now = at?;
        let mut eligible = self.files.get(file)?.iter().filter(|row| {
            let valid = || {
                Some(
                    utc(row.get("from")?.as_str()?)? <= now
                        && now <= utc(row.get("until")?.as_str()?)?,
                )
            };
            valid() == Some(true) && matches(row)
        });
        let one = eligible.next()?;
        eligible.next().is_none().then_some(one)
    }
    pub fn request(&mut self, station: &str, at: Option<i64>) {
        if self.requests.len() < 4096
            && (3..=4).contains(&station.len())
            && station
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            && station.bytes().any(|b| b.is_ascii_uppercase())
            && let Some(t) = at.and_then(|v| OffsetDateTime::from_unix_timestamp(v).ok())
        {
            self.requests
                .insert(format!("{station} {} {:02}:00 UTC", t.date(), t.hour()));
        }
    }
    pub fn stat(&mut self, id: &'static str) -> &mut Stat {
        let stat = self.stats.entry(id).or_default();
        let range = match id {
            "ahrs-w4-axis"
            | "obs-to-from"
            | "alt-baro-field"
            | "alt-cabin-behaviour"
            | "alt-cabin-suction"
            | "alt-check-false-alarms"
            | "pressurized-cabin"
            | "fisb-reception"
            | "fisb-products"
            | "fpl-sequencing" => self.position.or(self.range),
            _ => self.range,
        };
        if let Some(mut r) = range {
            if let Some(now) = self.range {
                r.to_ms = now.to_ms;
            }
            if stat.ranges.len() >= 8192 {
                self.overflow = true;
            } else if stat.ranges.last().is_none_or(|x| {
                x.flight != r.flight
                    || x.from_ms != r.from_ms
                    || x.position_source != r.position_source
            }) {
                stat.ranges.push(r);
            } else if let Some(x) = stat.ranges.last_mut() {
                x.to_ms = r.to_ms;
            }
        }
        stat
    }
    pub fn add(&mut self, id: &'static str, n: u64, ok: bool, detail: String, limit: &str) {
        let stat = self.stat(id);
        stat.record(n, ok, detail, limit);
    }
    pub fn identify(&mut self, id: &'static str, key: &str) {
        let stat = self.stat(id);
        if stat.segment_ids.len() >= 8192 && !stat.segment_ids.contains(key) {
            self.overflow = true;
        } else {
            stat.segment_ids.insert(key.to_owned());
        }
    }
    // Never reach a minimum by stitching short windows either side of a loss.
    // Different flights contribute their strongest continuous observation.
    pub fn end_segment(&mut self) {
        for stat in self.stats.values_mut() {
            let n = std::mem::take(&mut stat.segment);
            let ids = std::mem::take(&mut stat.segment_ids);
            let bins = std::mem::take(&mut stat.segment_bins);
            if n > stat.best
                || n == stat.best
                    && ids.difference(&stat.ids).count()
                        > stat.best_ids.difference(&stat.ids).count()
            {
                stat.best = n;
                stat.best_ids = ids;
                stat.best_bins = bins;
            }
        }
    }
    pub fn end_flight(&mut self) {
        if !self.flight_events.is_empty() {
            self.event_combinations.insert(0);
            let old = self.event_combinations.clone();
            for events in std::mem::take(&mut self.flight_events) {
                self.event_combinations
                    .extend(old.iter().map(|v| *v | events));
            }
        }
        self.gps.end_flight();
        for stat in self.stats.values_mut() {
            stat.ids.append(&mut stat.best_ids);
            if stat.ids.len() > 8192 {
                self.overflow = true;
            }
            let (a, b) = std::mem::take(&mut stat.best_bins);
            stat.bins.0 = stat.bins.0.saturating_add(a);
            stat.bins.1 = stat.bins.1.saturating_add(b);
            stat.have = stat.have.saturating_add(std::mem::take(&mut stat.best));
            if stat.bins != (0, 0) {
                stat.have = stat.bins.0.min(stat.bins.1);
            }
        }
    }
    fn finalize(&self, test: &Test, s: &mut Stat) {
        match test.id.as_str() {
            "fisb-tfr" | "fisb-advisories" => s.have = s.ids.len() as u64,
            "traffic-slots" if s.ids.len() < 3 => {
                let need = format!(
                    "{} matches from at least 3 aircraft ({} seen)",
                    test.needs,
                    s.ids.len()
                );
                s.inconclusive = Some(need.clone());
                s.pending = Some(need);
            }
            "alt-check-false-alarms" => self.exposure.complete(s),
            "gps-5hz" => self.gps.complete(s),
            "unknown-data" => self.channels.complete(s),
            "fisb-fields" => self.fields.complete(s),
            _ => {}
        }
        if test.id == "fisb-age" {
            s.values = self.ages.iter().map(|(id, a)| a.describe(*id)).collect();
        }
        if test.id == "fpl-sequencing" {
            s.have = self
                .event_combinations
                .iter()
                .map(|v| u64::from(v.count_ones()))
                .max()
                .unwrap_or_default();
        }
    }
    pub fn result(&mut self, test: Test) -> Entry {
        let mut s = self.stats.remove(test.id.as_str()).unwrap_or_default();
        self.finalize(&test, &mut s);
        let step = self.session.step(&test);
        let mut progress = self.session.progress(&test, &s);
        if test.id == "gps-5hz"
            && let Some(measurement) = self.gps.measurement()
        {
            progress.push_str(&format!(". {measurement}"));
        }
        let missing = !test.reference.is_empty() && !self.files.contains_key(&test.reference);
        let counterexample = s.why.clone();
        let verdict = if matches!(
            test.id.as_str(),
            "fisb-fields" | "hold-unknown" | "unknown-data"
        ) {
            if s.have > 0 || (test.id == "fisb-fields" && !self.fields.rejected_is_empty()) {
                Verdict::Seen
            } else {
                Verdict::NotSeen
            }
        } else if missing
            || s.have < test.needs
                && (s.pending.is_some() || !s.ranges.is_empty() || !test.reference.is_empty())
        {
            let need = if missing {
                test.reference.clone()
            } else {
                s.pending
                    .unwrap_or_else(|| format!("{} {} {}", test.needs, test.unit, test.reference))
            };
            Verdict::NotEnoughData { have: s.have, need }
        } else if let Some(need) = s.inconclusive {
            Verdict::NotEnoughData { have: s.have, need }
        } else if s.have == 0 {
            Verdict::NotSeen
        } else if let Some(why) = s.why {
            Verdict::Contradicted { why }
        } else {
            Verdict::Settled {
                value: s.values.join(" / "),
                uncertainty: s.uncertainty,
            }
        };
        let mut summary = crate::pilot::summary(&test, &verdict, s.have);
        if matches!(verdict, Verdict::NotEnoughData { .. })
            && let Some(why) = counterexample
        {
            summary = crate::pilot::partial(&test, s.have, s.conflicts, &why);
        }
        if test.area == "hold" && !progress.is_empty() {
            if s.have == 0
                && (test.id != "hold-unknown" || step.as_ref().is_some_and(|v| v.needs_retry))
            {
                summary = progress.clone();
            } else if matches!(verdict, Verdict::Settled { .. })
                && !step.as_ref().is_some_and(|v| v.active || v.needs_retry)
            {
                summary = crate::pilot::latest_hold(&test, s.have, &progress);
            }
        }
        s.values.append(&mut s.notes);
        Entry {
            group: crate::session::group(&test, &verdict, step.as_ref()),
            step,
            progress,
            test,
            verdict,
            conflicts: s.conflicts,
            summary,
            evidence: s.ranges,
            have: s.have,
            observations: s.values,
        }
    }
}
