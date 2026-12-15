//! Thin bindings over the Rust world. Dictionaries use the same lossless
//! timestamps and field names as the JSONL contract.

mod batch;
mod dataset;

use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::PathBuf;

use pyo3::{exceptions::PyValueError, prelude::*};
use serde::Serialize;
use sim_airspace::{
    AirspaceEnv, DeferDeparture, PadClosure, Scenario, SimInstant, Snapshot, TICKS_PER_SECOND,
    TickSpan, seconds,
};

use crate::error::SimPyError;

/// Register the public Python driver and dataset types.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<World>()?;
    m.add_class::<Checkpoint>()?;
    m.add_class::<dataset::Dataset>()?;
    m.add_class::<batch::Results>()?;
    m.add_function(wrap_pyfunction!(batch::run_batch, m)?)?;
    m.add_function(wrap_pyfunction!(defer_departure, m)?)?;
    m.add("AIRSPACE_EPISODE_BRIDGE", cfg!(feature = "episode-bridge"))?;
    m.add("AIRSPACE_TICKS_PER_SECOND", TICKS_PER_SECOND)?;
    Ok(())
}

fn dict(py: Python<'_>, data: &impl Serialize) -> PyResult<Py<PyAny>> {
    let json = serde_json::to_string(data).map_err(SimPyError::from)?;
    Ok(py.import("json")?.call_method1("loads", (json,))?.unbind())
}

fn actions(input: Option<&Bound<'_, PyAny>>) -> PyResult<Vec<DeferDeparture>> {
    let Some(value) = input else {
        return Ok(Vec::new());
    };
    let json: String = value
        .py()
        .import("json")?
        .call_method1("dumps", (value,))?
        .extract()?;
    Ok(serde_json::from_str(&json).map_err(SimPyError::from)?)
}

fn instant(value: &Bound<'_, PyAny>) -> PyResult<SimInstant> {
    if let Ok(s) = value.extract::<u64>() {
        return Ok(seconds(s));
    }
    let [s, ticks] = value.extract::<[u64; 2]>().map_err(|_| {
        PyValueError::new_err("time must be whole seconds or [seconds, subsecond_ticks]")
    })?;
    if ticks >= TICKS_PER_SECOND {
        return Err(PyValueError::new_err("subsecond ticks exceed one second"));
    }
    Ok(seconds(s).advanced(TickSpan::from_ticks(ticks)))
}

fn command(
    py: Python<'_>,
    at: SimInstant,
    flight_id: &str,
    until: SimInstant,
    action_id: Option<String>,
) -> PyResult<Py<PyAny>> {
    let id = action_id.unwrap_or_else(|| format!("hold/{flight_id}/{}", at.ticks_u128()));
    dict(py, &DeferDeparture::new(&id, at, flight_id, until))
}

/// Build a deferral solely from the policy frame's public timestamp.
#[pyfunction]
#[pyo3(signature=(frame, flight_id, until_s, action_id=None))]
fn defer_departure(
    py: Python<'_>,
    frame: &Bound<'_, PyAny>,
    flight_id: &str,
    until_s: &Bound<'_, PyAny>,
    action_id: Option<String>,
) -> PyResult<Py<PyAny>> {
    command(
        py,
        instant(&frame.get_item("at")?)?,
        flight_id,
        instant(until_s)?,
        action_id,
    )
}

/// In-memory checkpoint. Use JSONL for cross-process interchange.
#[pyclass(name = "AirspaceSnapshot", frozen)]
struct Checkpoint {
    inner: Snapshot,
}

/// Research driver for one world of interacting aircraft.
#[pyclass(name = "AirspaceEnv")]
struct World {
    inner: AirspaceEnv,
}

#[pymethods]
impl World {
    /// Load a versioned JSON file and optionally override the decision grid or demand.
    #[staticmethod]
    #[pyo3(signature=(path, *, step_ms=None, horizon_s=None, aircraft=None, trial=None))]
    fn load(
        path: PathBuf,
        step_ms: Option<u32>,
        horizon_s: Option<u32>,
        aircraft: Option<usize>,
        trial: Option<u64>,
    ) -> PyResult<Self> {
        let mut spec = Scenario::from_json(&fs::read_to_string(path)?).map_err(SimPyError::from)?;
        if let Some(ms) = step_ms {
            spec.step_ms = ms;
        }
        if let Some(s) = horizon_s {
            spec.horizon_s = s;
        }
        if let Some(n) = aircraft {
            spec.resize_demand(n).map_err(SimPyError::from)?;
        }
        if let Some(index) = trial {
            spec.trial = index;
        }
        Ok(Self {
            inner: AirspaceEnv::new(spec).map_err(SimPyError::from)?,
        })
    }

    /// Discard all state from the previous trial.
    #[pyo3(signature=(seed=0))]
    fn reset(&mut self, py: Python<'_>, seed: u64) -> PyResult<Py<PyAny>> {
        dict(py, &self.inner.reset(seed).map_err(SimPyError::from)?)
    }

    /// Read only published schedules, candidates, notices and motion records.
    fn observe(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        dict(py, &self.inner.observe())
    }

    /// Evaluator-only telemetry, never provided to a policy callback.
    fn truth(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        dict(py, self.inner.truth())
    }

    /// Advance one decision with a list of timestamped deferrals.
    #[pyo3(signature=(actions=None))]
    fn step(&mut self, py: Python<'_>, actions: Option<&Bound<'_, PyAny>>) -> PyResult<Py<PyAny>> {
        let commands = self::actions(actions)?;
        let result = py
            .detach(|| self.inner.step(&commands))
            .map_err(SimPyError::from)?;
        dict(py, &result)
    }

    /// Apply commands now, then run empty decisions up to the requested time in Rust.
    #[pyo3(signature=(target_s, actions=None))]
    fn advance_to(
        &mut self,
        py: Python<'_>,
        target_s: &Bound<'_, PyAny>,
        actions: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let commands = self::actions(actions)?;
        let target = instant(target_s)?;
        let result = py
            .detach(|| self.inner.advance_to(target, &commands))
            .map_err(SimPyError::from)?;
        dict(py, &result)
    }

    /// Capture the current pre-dispatch state.
    fn snapshot(&self) -> PyResult<Checkpoint> {
        Ok(Checkpoint {
            inner: self.inner.snapshot().map_err(SimPyError::from)?,
        })
    }

    /// Start an independent child from an opaque checkpoint.
    #[staticmethod]
    fn fork(snapshot: &Checkpoint) -> PyResult<Self> {
        Ok(Self {
            inner: AirspaceEnv::fork(&snapshot.inner).map_err(SimPyError::from)?,
        })
    }

    /// Atomically restore a compatible checkpoint.
    fn restore(&mut self, py: Python<'_>, snapshot: &Checkpoint) -> PyResult<Py<PyAny>> {
        dict(
            py,
            &self
                .inner
                .restore(&snapshot.inner)
                .map_err(SimPyError::from)?,
        )
    }

    /// Construct a command for step or run_batch. The world is unchanged.
    #[pyo3(signature=(flight_id, until_s, action_id=None))]
    fn defer_departure(
        &self,
        py: Python<'_>,
        flight_id: &str,
        until_s: &Bound<'_, PyAny>,
        action_id: Option<String>,
    ) -> PyResult<Py<PyAny>> {
        command(
            py,
            self.inner.now(),
            flight_id,
            instant(until_s)?,
            action_id,
        )
    }

    /// Inject a half-open pad outage and return the updated public frame.
    #[pyo3(signature=(pad_id, start_s, end_s, *, announced_at=None, notice_id=None))]
    fn close_pad(
        &mut self,
        py: Python<'_>,
        pad_id: String,
        start_s: &Bound<'_, PyAny>,
        end_s: &Bound<'_, PyAny>,
        announced_at: Option<&Bound<'_, PyAny>>,
        notice_id: Option<String>,
    ) -> PyResult<Py<PyAny>> {
        let start = instant(start_s)?;
        let notice = PadClosure {
            id: notice_id.unwrap_or_else(|| format!("closure/{pad_id}/{}", start.ticks_u128())),
            pad_id,
            start,
            end: instant(end_s)?,
            announced_at: announced_at
                .map(instant)
                .transpose()?
                .unwrap_or(self.inner.now()),
        };
        dict(py, &self.inner.close_pad(notice).map_err(SimPyError::from)?)
    }

    /// Run to the end, using FCFS or a callback accepting only a public frame.
    #[pyo3(signature=(policy=None))]
    fn rollout(&mut self, py: Python<'_>, policy: Option<Py<PyAny>>) -> PyResult<Py<PyAny>> {
        let mut policy = batch::Callback {
            first: None,
            policy,
        };
        let metrics = py
            .detach(|| self.inner.rollout(&mut policy, None))
            .map_err(SimPyError::from)?;
        dict(py, &metrics)
    }

    /// Evaluator-only actual flight times, metrics, lineage and digests.
    fn report(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        dict(py, &self.inner.report().map_err(SimPyError::from)?)
    }

    /// Export replayable typed streams without retaining a Python frame history.
    fn export_jsonl(&self, py: Python<'_>, path: PathBuf) -> PyResult<()> {
        let file = File::create(path)?;
        py.detach(|| self.inner.export_jsonl(BufWriter::new(file)))
            .map_err(SimPyError::from)?;
        Ok(())
    }

    /// Read and verify a cross-process transcript, returning a live world.
    #[staticmethod]
    fn replay_jsonl(py: Python<'_>, path: PathBuf) -> PyResult<Self> {
        let file = File::open(path)?;
        let inner = py
            .detach(|| AirspaceEnv::replay_jsonl(BufReader::new(file)))
            .map_err(SimPyError::from)?;
        Ok(Self { inner })
    }
}
