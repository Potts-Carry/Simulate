//! Versioned cross-process replay. Only submitted commands and driver inputs
//! are required in hot memory. Reconstruct the full trajectory offline.

use std::io::{BufRead, Write};

use serde::{Deserialize, Serialize};
use sim_spacetime::sim_instant_serde;

use super::{AirspaceEnv, Injection, Input, Manifest};
use crate::{
    AIRSPACE_SCHEMA_VERSION, DeferDeparture, Error, Event, Execution, ObservationFrame, Scenario,
    SimInstant, Step, StopReason, TruthFrame,
};

mod windows;
pub use windows::{RolloutDataset, Target, Window, WindowConfig};

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Header {
    scenario: Scenario,
    manifest: Manifest,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct End {
    #[serde(with = "sim_instant_serde")]
    at: SimInstant,
    reason: Option<StopReason>,
    event_digest: String,
    state_digest: String,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "stream",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Record {
    Header(Box<Header>),
    Exogenous(Injection),
    Observation(ObservationFrame),
    Truth(TruthFrame),
    Submitted(Vec<DeferDeparture>),
    Execution(Execution),
    Event(Event),
    End(End),
}

fn transitions(step: Step, published: usize) -> impl Iterator<Item = Record> {
    let mut events = step.events.into_iter().skip(published).peekable();
    let mut outcomes = step.outcomes.into_iter().peekable();
    std::iter::from_fn(move || match (events.peek(), outcomes.peek()) {
        (Some(event), Some(outcome)) if event.sequence < outcome.sequence => {
            events.next().map(Record::Event)
        }
        (_, Some(_)) => outcomes.next().map(Record::Execution),
        _ => events.next().map(Record::Event),
    })
}

impl AirspaceEnv {
    // An immediate announcement belongs before the observation it changes.
    // Leave those events in the live checkpoint for step() and skip them
    // when writing the step's remaining records.
    fn publish(&mut self, i: &Injection) -> Result<impl Iterator<Item = Record> + '_, Error> {
        if i.injected_at != self.now() {
            return Err(Error::Replay);
        }
        let previous = self.state.events.len();
        self.close_pad(i.closure.clone())?;
        Ok(self
            .state
            .events
            .iter()
            .skip(previous)
            .cloned()
            .map(Record::Event))
    }

    // A fork may precede, follow, or separate immediate injections at the
    // same boundary. Bind lineage to an actual prefix of the replay.
    fn match_parent(&mut self, manifest: &Manifest) -> Result<(), Error> {
        if self.parent.is_none()
            && let Some(parent) = &manifest.parent
            && parent.at == self.now()
            && parent.snapshot_digest == self.state_digest()?.to_hex()
        {
            self.parent = Some(parent.clone());
        }
        Ok(())
    }

    fn end_record(&self) -> Result<Record, Error> {
        Ok(Record::End(End {
            at: self.now(),
            reason: self.reason(),
            event_digest: self.event_digest(),
            state_digest: self.state_digest()?.to_hex(),
        }))
    }

    fn walk(&self, mut push: impl FnMut(Record) -> Result<(), Error>) -> Result<(), Error> {
        let mut env = Self::initialize(self.network.clone(), self.state.seed)?;
        let mut inputs = self.inputs().iter().peekable();
        loop {
            while let Some(Input::Exogenous(i)) = inputs.peek() {
                if i.injected_at != env.now() {
                    break;
                }
                push(Record::Exogenous(i.clone()))?;
                for announcement in env.publish(i)? {
                    push(announcement)?;
                }
                inputs.next();
            }
            push(Record::Observation(env.observe()))?;
            push(Record::Truth(env.truth().clone()))?;
            if env.now() == self.now() {
                break;
            }
            let commands = match inputs.peek() {
                Some(Input::Actions(list)) if list.first().is_some_and(|a| a.at == env.now()) => {
                    inputs.next();
                    list.as_slice()
                }
                _ => &[],
            };
            push(Record::Submitted(commands.to_vec()))?;
            let published = env.state.events.len();
            for row in transitions(env.step(commands)?, published) {
                push(row)?;
            }
        }
        if inputs.next().is_some() || env.state_digest()? != self.state_digest()? {
            return Err(Error::Replay);
        }
        Ok(())
    }

    /// Stream separate JSONL records for observations, truth, actions,
    /// executions, events and interventions, with a replay header and footer.
    /// Replays the input log without mutating this branch.
    pub fn export_jsonl(&self, mut writer: impl Write) -> Result<(), Error> {
        let mut write = |row: Record| -> Result<(), Error> {
            serde_json::to_writer(&mut writer, &row)?;
            writer.write_all(b"\n")?;
            Ok(())
        };
        write(Record::Header(Box::new(Header {
            scenario: self.scenario().clone(),
            manifest: self.manifest(),
        })))?;
        self.walk(&mut write)?;
        write(self.end_record()?)?;
        writer.flush()?;
        Ok(())
    }

    /// Re-execute the submitted inputs. Validate every observation, truth sample,
    /// lifecycle transition, dispatch event and final digest as the file streams in.
    pub fn replay_jsonl(reader: impl BufRead) -> Result<Self, Error> {
        let mut lines = reader.lines();
        let mut next = || -> Result<Record, Error> {
            Ok(serde_json::from_str(&lines.next().ok_or(Error::Replay)??)?)
        };
        let Record::Header(header) = next()? else {
            return Err(Error::Replay);
        };
        let Header { scenario, manifest } = *header;
        if manifest.schema_version != AIRSPACE_SCHEMA_VERSION {
            return Err(Error::Schema(manifest.schema_version));
        }
        let mut env = Self::new(scenario)?;
        env.reset(manifest.seed)?;
        loop {
            env.match_parent(&manifest)?;
            let mut row = next()?;
            while let Record::Exogenous(i) = row {
                for expected in env.publish(&i)? {
                    if next()? != expected {
                        return Err(Error::Replay);
                    }
                }
                env.match_parent(&manifest)?;
                row = next()?;
            }
            if row != Record::Observation(env.observe())
                || next()? != Record::Truth(env.truth().clone())
            {
                return Err(Error::Replay);
            }
            let input = next()?;
            if let Record::Submitted(actions) = input {
                let published = env.state.events.len();
                for expected in transitions(env.step(&actions)?, published) {
                    if next()? != expected {
                        return Err(Error::Replay);
                    }
                }
                continue;
            }
            if input != env.end_record()? || env.manifest() != manifest || lines.next().is_some() {
                return Err(Error::Replay);
            }
            return Ok(env);
        }
    }
}
