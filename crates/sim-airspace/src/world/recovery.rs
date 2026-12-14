use std::io::{self, BufWriter, Write};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sim_spacetime::{ContentHash, DomainHasher, sim_instant_serde};

use super::{AirspaceEnv, Input, Network, State};
use crate::{
    AIRSPACE_SCHEMA_VERSION, Error, Model, ObservationFrame, SimInstant, TICKS_PER_SECOND,
};

// Stream the ordered serde representation. Large delayed-delivery queues
// should not require another whole-world allocation just to compute a hash.
struct DigestWriter<'a>(&'a mut DomainHasher);

impl Write for DigestWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write_unframed(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// An opaque in-memory checkpoint. Use the JSONL transcript for interchange.
#[derive(Clone)]
pub struct Snapshot {
    network: Arc<Network>,
    state: State,
    digest: ContentHash,
    parent: Option<ForkPoint>,
    #[cfg(feature = "episode-bridge")]
    episode: Option<sim_scenario::EpisodeSnapshot>,
}

/// Research lineage. Excluded from canonical state and event hashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForkPoint {
    /// Content digest of the pre-intervention snapshot.
    pub snapshot_digest: String,
    /// Decision time of the fork.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
}

/// Reproduction metadata for the research driver. Never part of policy input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Transcript schema.
    pub schema_version: u32,
    /// Master clock frequency.
    pub ticks_per_second: u64,
    /// Scenario start in UTC Unix seconds.
    pub start_utc_unix_s: i64,
    /// Exact decision period.
    pub step_ticks: u64,
    /// Epoch including the built-in time-scale catalog.
    pub epoch_digest: String,
    /// Spatial, dynamics and resource assumptions.
    pub model: Model,
    /// SHA-256 binding to normalized scenario and epoch.
    pub config_digest: String,
    /// Trial seed.
    pub seed: u64,
    /// Independent trial index.
    pub trial: u64,
    /// Immediate parent, if this run is a fork.
    pub parent: Option<ForkPoint>,
    /// Ordered intervention kinds and ids. The input streams carry their full values.
    pub interventions: Vec<String>,
    /// Assign this entire shared-prefix family to a single dataset split.
    pub split_group_key: String,
}

impl AirspaceEnv {
    /// Hash the entire deterministic ledger and current state, including
    /// undelivered samples and the inputs that drive the native episode.
    pub fn state_digest(&self) -> Result<ContentHash, Error> {
        let mut hash = DomainHasher::new(b"sim-airspace:state:v1");
        hash.write_hash(self.network.digest);
        {
            let mut writer = BufWriter::new(DigestWriter(&mut hash));
            serde_json::to_writer(&mut writer, &self.state)?;
            writer.flush()?;
        }
        Ok(hash.finish())
    }

    /// Capture this decision, including pending events, samples and native dynamics.
    pub fn snapshot(&self) -> Result<Snapshot, Error> {
        Ok(Snapshot {
            network: self.network.clone(),
            state: self.state.clone(),
            digest: self.state_digest()?,
            parent: self.parent.clone(),
            #[cfg(feature = "episode-bridge")]
            episode: self
                .bridge
                .as_ref()
                .map(|bridge| bridge.snapshot())
                .transpose()?,
        })
    }

    /// Resume an exact copy of this checkpoint, preserving its existing lineage.
    pub fn resume(snapshot: &Snapshot) -> Result<Self, Error> {
        #[cfg(feature = "episode-bridge")]
        let bridge = super::bridge::Bridge::resume(
            &snapshot.network.spec,
            snapshot.state.seed,
            snapshot.episode.as_ref(),
        )?;
        Ok(Self {
            network: snapshot.network.clone(),
            state: snapshot.state.clone(),
            parent: snapshot.parent.clone(),
            #[cfg(feature = "episode-bridge")]
            bridge,
        })
    }

    /// Resume a compatible checkpoint. Validation and native restoration
    /// happen in a new world before changing the receiver.
    pub fn restore(&mut self, snapshot: &Snapshot) -> Result<ObservationFrame, Error> {
        if snapshot.network.digest != self.network.digest {
            return Err(Error::IncompatibleSnapshot);
        }
        *self = Self::resume(snapshot)?;
        Ok(self.observe())
    }

    /// Create an independent child without advancing the parent or consuming the snapshot.
    pub fn fork(snapshot: &Snapshot) -> Result<Self, Error> {
        let mut child = Self::resume(snapshot)?;
        child.parent = Some(ForkPoint {
            snapshot_digest: snapshot.digest.to_hex(),
            at: snapshot.state.now,
        });
        Ok(child)
    }

    /// Reproduction and split metadata, separate from the public observation.
    #[must_use]
    pub fn manifest(&self) -> Manifest {
        let spec = self.scenario();
        let mut group = DomainHasher::new(b"sim-airspace:family:v1");
        group.write_hash(self.network.digest);
        group.write_u64(self.state.seed);
        group.write_u64(spec.trial);
        let mut interventions = Vec::new();
        for input in self.inputs() {
            match input {
                Input::Exogenous(i) => interventions.push(format!("close_pad/{}", i.closure.id)),
                Input::Actions(actions) => interventions
                    .extend(actions.iter().map(|a| format!("defer_departure/{}", a.id))),
            }
        }
        Manifest {
            schema_version: AIRSPACE_SCHEMA_VERSION,
            ticks_per_second: TICKS_PER_SECOND,
            start_utc_unix_s: spec.start_utc_unix_s,
            step_ticks: spec.period().ticks(),
            epoch_digest: self.epoch().content_hash().to_hex(),
            model: Model::description(spec.cruise.is_some()),
            config_digest: self.network.digest.to_hex(),
            seed: self.state.seed,
            trial: spec.trial,
            parent: self.parent.clone(),
            interventions,
            split_group_key: group.finish().to_hex(),
        }
    }
}
