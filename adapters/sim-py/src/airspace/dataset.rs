use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;

use pyo3::{exceptions::PyIndexError, prelude::*};
use sim_airspace::{RolloutDataset, WindowConfig};

use super::{World, dict};
use crate::error::SimPyError;

/// A single branch's public histories, behavior labels and masked future truth.
#[pyclass(name = "RolloutDataset", frozen)]
pub(super) struct Dataset {
    inner: RolloutDataset,
}

#[pymethods]
impl Dataset {
    /// Build from one live or replayed world, starting at its most recent reset.
    #[new]
    fn new(py: Python<'_>, world: &World, history_s: u32, horizons_s: Vec<u32>) -> PyResult<Self> {
        let config = WindowConfig {
            history_s,
            horizons_s,
        };
        let inner = py
            .detach(|| RolloutDataset::new(&world.inner, config))
            .map_err(SimPyError::from)?;
        Ok(Self { inner })
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }

    fn __getitem__(&self, py: Python<'_>, index: usize) -> PyResult<Py<PyAny>> {
        let sample = self
            .inner
            .window(index)
            .ok_or_else(|| PyIndexError::new_err(index))?;
        dict(py, &sample)
    }

    /// Partition entire families together to prevent shared history leakage.
    #[getter]
    fn split_group_key(&self) -> &str {
        self.inner.split_group_key()
    }

    /// Convert at most count consecutive examples in one call.
    #[pyo3(signature=(start=0,count=64))]
    fn chunk(&self, py: Python<'_>, start: usize, count: usize) -> PyResult<Py<PyAny>> {
        dict(py, &self.inner.chunk(start, count).collect::<Vec<_>>())
    }

    /// Stream training windows as JSONL directly from Rust.
    fn export_jsonl(&self, py: Python<'_>, path: PathBuf) -> PyResult<()> {
        let file = File::create(path)?;
        py.detach(|| self.inner.export_jsonl(BufWriter::new(file)))
            .map_err(SimPyError::from)?;
        Ok(())
    }
}
