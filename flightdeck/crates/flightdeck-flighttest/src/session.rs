//! Presentation data rebuilt from verified markers in input order (current flight first).
use crate::{
    Test, Verdict,
    catalog::{Book, Stat},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Current or last recorded pilot input for a ramp question.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Step {
    /// Marker key, including keys from older recordings.
    pub id: String,
    /// Label for the typed value.
    pub input: String,
    /// A start without a finish in the current interval.
    pub active: bool,
    /// The most recent attempt did not produce a usable reply.
    pub needs_retry: bool,
    /// Last finished value, never inferred from a reply.
    pub value: String,
    /// Whether an empty note is allowed.
    pub optional: bool,
    /// Separate before and after values.
    pub comparison: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Session {
    steps: BTreeMap<String, (usize, Step)>,
    distinct: BTreeMap<&'static str, BTreeSet<String>>,
    pub receipts: BTreeMap<&'static str, u64>,
    answers: BTreeMap<&'static str, (usize, String, bool)>,
    pub swept: bool,
}

impl Session {
    pub fn configure(&mut self, tests: &[Test]) {
        for t in tests {
            if let Some((id, input)) = &t.control {
                self.steps.insert(
                    id.clone(),
                    (
                        0,
                        Step {
                            id: id.clone(),
                            input: input.clone(),
                            optional: matches!(
                                id.as_str(),
                                "hold-unknown" | "unknown-data" | "boxes" | "silent-channels"
                            ),
                            comparison: id == "constraint",
                            ..Step::default()
                        },
                    ),
                );
            }
        }
    }
    pub fn marker(&mut self, flight: usize, label: &str, detail: &str) {
        if flight == 1 && label == "PROBE_SWEEP_END" {
            self.swept = true;
        }
        let (key, value) = match label {
            "STEP_START" => (detail, None),
            "STEP_END" => match detail.split_once(" value=") {
                Some((k, v)) => (k, Some(v)),
                None => return,
            },
            _ => return,
        };
        let id = match key {
            "obs-fix" => "obs-vor",
            "hold-turn" => "hold-left",
            "hold-distance" => "hold-nm",
            _ => key,
        };
        if let Some((source, step)) = self.steps.get_mut(id)
            && (*source == 0 || *source == flight)
        {
            *source = flight;
            step.active = value.is_none() && flight == 1;
            step.value = value.unwrap_or_default().chars().take(128).collect();
        }
    }
    pub fn interrupt(&mut self, flight: usize) {
        for (source, step) in self.steps.values_mut() {
            if *source == flight {
                step.active = false;
            }
        }
    }
    pub fn step(&self, test: &Test) -> Option<Step> {
        let mut step = self.steps.get(&test.control.as_ref()?.0)?.1.clone();
        step.needs_retry = self.answers.get(test.id.as_str()).is_some_and(|a| a.2);
        Some(step)
    }
    pub fn receipt_id(&mut self, key: &'static str, value: &str) {
        if self
            .distinct
            .entry(key)
            .or_default()
            .insert(value.to_string())
        {
            self.received(key);
        }
    }
    pub fn received(&mut self, key: &'static str) {
        let count = self.receipts.entry(key).or_default();
        *count = count.wrapping_add(1);
    }
    pub fn progress(&self, test: &Test, s: &Stat) -> String {
        if test.location == "ramp" {
            return self
                .answers
                .get(test.id.as_str())
                .map(|(_, v, _)| v.clone())
                .unwrap_or_default();
        }
        if test.id == "fisb-fields" {
            return format!("{} formats seen", s.have);
        }
        if let Some(n) = self.receipts.get(test.id.as_str()) {
            return format!("{n} of {} received for comparison", test.needs);
        }
        format!("{} of {} {}", s.have, test.needs, test.unit)
    }
}
impl Book {
    pub fn answer(&mut self, id: &'static str, message: String) {
        self.feedback(id, message, false);
    }
    pub fn retry(&mut self, id: &'static str, message: String) {
        self.feedback(id, message, true);
    }
    fn feedback(&mut self, id: &'static str, message: String, retry: bool) {
        let flight = self.range.map_or(0, |r| r.flight);
        let (first, current, needs_retry) =
            self.session
                .answers
                .entry(id)
                .or_insert((flight, String::new(), false));
        if *first == flight {
            *current = message;
            *needs_retry = retry;
        }
    }
}

pub(crate) fn group(test: &Test, verdict: &Verdict, step: Option<&Step>) -> String {
    if test.location == "ramp"
        && matches!(verdict, Verdict::Settled { .. })
        && !step.is_some_and(|s| s.active || s.needs_retry)
    {
        return "settled".into();
    }
    test.location.clone()
}
