//! Policies and sinks sit on opposite sides of the information boundary.

use std::collections::{BTreeMap, btree_map::Entry};

use crate::{
    AirspaceEnv, DeferDeparture, Error, Metrics, ObservationFrame, Snapshot, Step, TruthFrame,
};

/// A scheduling policy can inspect delivered records and the frame's
/// candidates. The driver owns the policy for one run, never the world.
pub trait Policy {
    /// Decide at the observation's exact timestamp.
    fn decide(&mut self, frame: &ObservationFrame) -> Result<Vec<DeferDeparture>, Error>;
}

impl<F> Policy for F
where
    F: FnMut(&ObservationFrame) -> Result<Vec<DeferDeparture>, Error>,
{
    fn decide(&mut self, frame: &ObservationFrame) -> Result<Vec<DeferDeparture>, Error> {
        self(frame)
    }
}

/// No extra holds. The resource allocator grants earliest feasible takeoff
/// with a stable flight-id tie break.
#[derive(Debug, Default, Clone, Copy)]
pub struct Fcfs;

impl Policy for Fcfs {
    fn decide(&mut self, _frame: &ObservationFrame) -> Result<Vec<DeferDeparture>, Error> {
        Ok(Vec::new())
    }
}

/// Borrowed streaming record for evaluation, never for policy inference.
pub struct Transition<'a> {
    /// Public information used by the decision maker.
    pub before: &'a ObservationFrame,
    /// Submitted interventions at the start of this interval.
    pub actions: &'a [DeferDeparture],
    /// Public events, outcomes and next observation.
    pub step: &'a Step,
    /// Exact evaluator state at the reached boundary.
    pub truth: &'a TruthFrame,
}

/// Streaming callback. Records can be reduced or written without retaining the rollout.
pub type Sink<'a> = dyn FnMut(Transition<'_>) -> Result<(), Error> + 'a;

impl AirspaceEnv {
    /// Run to completion with the supplied policy and an optional streaming sink.
    /// Pass `None` for summary-only output. No policy is retained across resets.
    pub fn rollout(
        &mut self,
        policy: &mut dyn Policy,
        mut sink: Option<&mut Sink<'_>>,
    ) -> Result<Metrics, Error> {
        let mut before = self.observe();
        while self.reason().is_none() {
            let actions = policy.decide(&before)?;
            let step = self.step(&actions)?;
            if let Some(record) = &mut sink {
                record(Transition {
                    before: &before,
                    actions: &actions,
                    step: &step,
                    truth: self.truth(),
                })?;
            }
            before = step.observation;
        }
        Ok(self.metrics())
    }
}

/// One independent world, including any shared-prefix input log and a fresh policy.
pub struct BatchJob<'a> {
    snapshot: Snapshot,
    policy: Box<dyn Policy + 'a>,
    sink: Option<&'a mut Sink<'a>>,
}

impl<'a> BatchJob<'a> {
    /// Continue this exact branch. Use [AirspaceEnv::fork] before taking the
    /// checkpoint when distinct intervention lineages should be recorded.
    pub fn new(snapshot: Snapshot, policy: impl Policy + 'a) -> Self {
        Self {
            snapshot,
            policy: Box::new(policy),
            sink: None,
        }
    }

    /// Stream this job's transitions to the evaluator. A sink error fails
    /// only this job. Other jobs can use different sinks or omit them.
    #[must_use]
    pub fn with_sink(mut self, sink: &'a mut Sink<'a>) -> Self {
        self.sink = Some(sink);
        self
    }

    fn run(mut self) -> Result<AirspaceEnv, Error> {
        let mut env = AirspaceEnv::resume(&self.snapshot)?;
        env.rollout(self.policy.as_mut(), self.sink)?;
        Ok(env)
    }
}

/// Outcomes keyed by caller-specified job id, including individual rejections.
pub type BatchResults = BTreeMap<String, Result<AirspaceEnv, Error>>;

/// Run B independent worlds. Within a world N flights compete for the same
/// pads. Neither job order nor neighboring failures enter the random keys.
pub fn run_batch<'a>(jobs: impl IntoIterator<Item = (String, BatchJob<'a>)>) -> BatchResults {
    let mut out = BTreeMap::new();
    for (id, job) in jobs {
        match out.entry(id) {
            Entry::Vacant(slot) => {
                slot.insert(job.run());
            }
            Entry::Occupied(mut slot) => {
                let id = slot.key().clone();
                *slot.get_mut() = Err(Error::DuplicateId(id));
            }
        }
    }
    out
}
