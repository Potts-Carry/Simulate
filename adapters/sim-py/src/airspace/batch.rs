use pyo3::{
    exceptions::{PyKeyError, PyValueError},
    prelude::*,
    types::PyDict,
};
use sim_airspace::{
    AirspaceEnv, BatchJob, BatchResults, DeferDeparture, Error, ObservationFrame, Policy, Snapshot,
};

use super::{World, dict};
use crate::error::SimPyError;

pub(super) struct Callback {
    pub(super) first: Option<Vec<DeferDeparture>>,
    pub(super) policy: Option<Py<PyAny>>,
}

impl Policy for Callback {
    fn decide(&mut self, frame: &ObservationFrame) -> Result<Vec<DeferDeparture>, Error> {
        if let Some(first) = self.first.take() {
            return Ok(first);
        }
        let Some(policy) = &self.policy else {
            return Ok(Vec::new());
        };
        Python::attach(|py| {
            let output = policy.bind(py).call1((dict(py, frame)?,))?;
            super::actions(Some(&output))
        })
        .map_err(|error| Error::Policy(error.to_string()))
    }
}

fn prepare(
    value: &Bound<'_, PyAny>,
    commands: Option<Bound<'_, PyAny>>,
    policy: Option<Bound<'_, PyAny>>,
) -> Result<(Snapshot, Callback), Error> {
    let world = value
        .extract::<PyRef<'_, World>>()
        .map_err(|_| Error::Invalid("job needs an AirspaceEnv"))?;
    let first = commands
        .map(|items| super::actions(Some(&items)))
        .transpose()
        .map_err(|e| Error::Policy(e.to_string()))?;
    if world.inner.reason().is_some() && first.as_ref().is_some_and(|items| !items.is_empty()) {
        return Err(Error::Finished);
    }
    let callback = Callback {
        first,
        policy: policy.map(Bound::unbind),
    };
    Ok((world.inner.snapshot()?, callback))
}

/// Run independent copies of a mapping of stable ids to worlds. An explicit
/// action list overrides the first policy decision for that job.
#[pyfunction]
#[pyo3(signature=(jobs, *, actions=None, policies=None))]
pub(super) fn run_batch(
    py: Python<'_>,
    jobs: &Bound<'_, PyDict>,
    actions: Option<&Bound<'_, PyDict>>,
    policies: Option<&Bound<'_, PyDict>>,
) -> PyResult<Results> {
    for options in [actions, policies].into_iter().flatten() {
        for key in options.keys().iter() {
            if !jobs.contains(&key)? {
                return Err(PyKeyError::new_err(key.to_string()));
            }
        }
    }
    let mut work = Vec::new();
    let mut inner = BatchResults::new();
    for (key, value) in jobs.iter() {
        let id: String = key.extract()?;
        let first = actions.map(|d| d.get_item(&key)).transpose()?.flatten();
        let policy = policies.map(|d| d.get_item(&key)).transpose()?.flatten();
        match prepare(&value, first, policy) {
            Ok((snapshot, callback)) => work.push((id, snapshot, callback)),
            Err(error) => {
                inner.insert(id, Err(error));
            }
        }
    }
    inner.extend(py.detach(move || {
        sim_airspace::run_batch(
            work.into_iter()
                .map(|(id, snapshot, policy)| (id, BatchJob::new(snapshot, policy))),
        )
    }));
    Ok(Results { inner })
}

/// Independent branch results including per-job errors.
#[pyclass(name = "AirspaceResults", frozen)]
pub(super) struct Results {
    inner: BatchResults,
}

#[pymethods]
impl Results {
    /// Return reports keyed by job id. Each failed job has an error field.
    fn compare(&self, py: Python<'_>) -> PyResult<Py<PyDict>> {
        let output = PyDict::new(py);
        for (id, outcome) in &self.inner {
            match outcome {
                Ok(env) => {
                    output.set_item(id, dict(py, &env.report().map_err(SimPyError::from)?)?)?
                }
                Err(error) => {
                    let rejected = PyDict::new(py);
                    rejected.set_item("error", error.to_string())?;
                    output.set_item(id, rejected)?;
                }
            }
        }
        Ok(output.unbind())
    }

    /// A resumable, independent copy of one completed run for export or windowing.
    fn world(&self, id: &str) -> PyResult<World> {
        let outcome = self
            .inner
            .get(id)
            .ok_or_else(|| PyKeyError::new_err(id.to_owned()))?;
        let env = outcome
            .as_ref()
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        let saved = env.snapshot().map_err(SimPyError::from)?;
        Ok(World {
            inner: AirspaceEnv::resume(&saved).map_err(SimPyError::from)?,
        })
    }
}
