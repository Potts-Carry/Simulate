use std::collections::BTreeSet;
use std::io::Write;

use serde::{Deserialize, Serialize};
use sim_spacetime::sim_instant_serde;

use super::Record;
use crate::{
    AIRSPACE_SCHEMA_VERSION, AirspaceEnv, Candidate, DeferDeparture, Entry, Error,
    ObservationFrame, SimInstant, TruthFrame, span,
};

/// Decision-time history and exact future offsets in whole seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowConfig {
    /// Include every public observation in [decision - history, decision].
    pub history_s: u32,
    /// Positive distinct offsets on the decision grid, in requested order.
    pub horizons_s: Vec<u32>,
}

/// One ex-post evaluation label. No endpoint padding or interpolation.
#[derive(Debug, Serialize)]
pub struct Target<'a> {
    /// Seconds after the decision.
    pub horizon_s: u32,
    /// Requested absolute time, even if missing.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// True exactly when the requested sample exists in this rollout.
    pub valid: bool,
    /// Undelayed evaluator state. Absent beyond the observed suffix.
    pub truth: Option<&'a TruthFrame>,
}

/// A causal training example. Only history and candidates are policy features.
#[derive(Debug, Serialize)]
pub struct Window<'a> {
    /// Format version.
    pub schema_version: u32,
    /// Group all windows from all siblings in the same split.
    pub split_group_key: &'a str,
    /// Requested look-back in seconds.
    pub history_s: u32,
    /// First available decision in the inclusive history.
    #[serde(with = "sim_instant_serde")]
    pub history_start: SimInstant,
    /// Last historical observation and decision instant.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// False near reset when the requested look-back has not yet elapsed.
    pub history_complete: bool,
    /// Time-ordered public frames, with per-measurement validity and masks.
    pub history: Vec<&'a ObservationFrame>,
    /// Commands available before submission at this decision.
    pub candidates: &'a [Entry<Candidate>],
    /// Ex-post behavior labels at this decision. Never input features.
    pub recorded_actions: &'a [DeferDeparture],
    /// Future labels and explicit validity.
    pub targets: Vec<Target<'a>>,
}

/// One offline timeline reconstructed from a single uninterrupted world.
/// Windows borrow samples, so overlapping histories store each frame only once.
pub struct RolloutDataset {
    config: WindowConfig,
    key: String,
    observations: Vec<ObservationFrame>,
    actions: Vec<Vec<DeferDeparture>>,
    truth: Vec<TruthFrame>,
}

impl RolloutDataset {
    /// Recover the whole branch including the shared prefix, back to its last reset.
    pub fn new(env: &AirspaceEnv, config: WindowConfig) -> Result<Self, Error> {
        let mut seen = BTreeSet::new();
        let period = env.scenario().period().ticks_u128();
        if config.horizons_s.is_empty()
            || config
                .horizons_s
                .iter()
                .any(|&s| s == 0 || !seen.insert(s) || !span(s).ticks_u128().is_multiple_of(period))
        {
            return Err(Error::Invalid(
                "horizons must be positive, distinct and on the decision grid",
            ));
        }
        let mut dataset = Self {
            config,
            key: env.manifest().split_group_key,
            observations: Vec::new(),
            actions: Vec::new(),
            truth: Vec::new(),
        };
        env.walk(|record| {
            match record {
                Record::Observation(frame) => dataset.observations.push(frame),
                Record::Submitted(actions) => dataset.actions.push(actions),
                Record::Truth(frame) => dataset.truth.push(frame),
                _ => {}
            }
            Ok(())
        })?;
        Ok(dataset)
    }

    /// Number of decisions with recorded actions. The final state is a target only.
    #[must_use]
    pub fn len(&self) -> usize {
        self.actions.len()
    }

    /// Whether the world has yet to make a decision.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    /// Stable family identifier for train/evaluation partitioning.
    #[must_use]
    pub fn split_group_key(&self) -> &str {
        &self.key
    }

    /// One decision with inclusive history and masked future targets.
    #[must_use]
    pub fn window(&self, index: usize) -> Option<Window<'_>> {
        let recorded_actions = self.actions.get(index)?;
        let current = self.observations.get(index)?;
        let at = current.at;
        let duration = span(self.config.history_s).ticks_u128();
        let cutoff = at.ticks_u128().saturating_sub(duration);
        let first = self
            .observations
            .partition_point(|r| r.at.ticks_u128() < cutoff);
        let history_start = self.observations.get(first)?.at;
        let history = self.observations.get(first..=index)?.iter().collect();
        let targets = self
            .config
            .horizons_s
            .iter()
            .map(|&horizon_s| {
                let at = at.advanced(span(horizon_s));
                let truth = self
                    .truth
                    .binary_search_by_key(&at, |r| r.at)
                    .ok()
                    .and_then(|i| self.truth.get(i));
                Target {
                    horizon_s,
                    at,
                    valid: truth.is_some(),
                    truth,
                }
            })
            .collect();
        Some(Window {
            schema_version: AIRSPACE_SCHEMA_VERSION,
            split_group_key: &self.key,
            history_s: self.config.history_s,
            history_start,
            at,
            history_complete: at.ticks_u128() >= duration,
            history,
            candidates: &current.candidates,
            recorded_actions,
            targets,
        })
    }

    /// Consecutive windows suitable for one Python call or a streaming consumer.
    pub fn chunk(&self, start: usize, count: usize) -> impl Iterator<Item = Window<'_>> {
        (start..self.len())
            .take(count)
            .filter_map(|index| self.window(index))
    }

    /// One self-contained training example per line.
    pub fn export_jsonl(&self, mut writer: impl Write) -> Result<(), Error> {
        for window in self.chunk(0, self.len()) {
            serde_json::to_writer(&mut writer, &window)?;
            writer.write_all(b"\n")?;
        }
        writer.flush()?;
        Ok(())
    }
}
