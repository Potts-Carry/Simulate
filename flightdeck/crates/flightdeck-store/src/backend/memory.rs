//! Pure-Rust in-memory B-tree store used on `wasm32-unknown-unknown` and in tests.

use std::collections::BTreeMap;
use std::sync::RwLock;

use super::{KvRows, TableCommit};
use crate::error::StoreError;

type TableMap = BTreeMap<&'static str, BTreeMap<Vec<u8>, Vec<u8>>>;

pub(crate) struct MemoryStore {
    tables: RwLock<TableMap>,
}

impl MemoryStore {
    pub(crate) fn new(table_names: &[&'static str]) -> Self {
        let mut map = BTreeMap::new();
        for &name in table_names {
            map.insert(name, BTreeMap::new());
        }
        Self {
            tables: RwLock::new(map),
        }
    }

    pub(crate) fn get(
        &self,
        table: &'static str,
        key: &[u8],
    ) -> Result<Option<Vec<u8>>, StoreError> {
        let guard = self
            .tables
            .read()
            .map_err(|_| StoreError::Backend("memory store lock poisoned".to_owned()))?;
        Ok(guard.get(table).and_then(|t| t.get(key).cloned()))
    }

    pub(crate) fn list_all(&self, table: &'static str) -> Result<KvRows, StoreError> {
        let guard = self
            .tables
            .read()
            .map_err(|_| StoreError::Backend("memory store lock poisoned".to_owned()))?;
        Ok(guard
            .get(table)
            .map(|t| t.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default())
    }

    pub(crate) fn list_prefix(
        &self,
        table: &'static str,
        prefix: &[u8],
    ) -> Result<KvRows, StoreError> {
        let guard = self
            .tables
            .read()
            .map_err(|_| StoreError::Backend("memory store lock poisoned".to_owned()))?;
        let Some(map) = guard.get(table) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for (k, v) in map.range(prefix.to_vec()..) {
            if !k.starts_with(prefix) {
                break;
            }
            out.push((k.clone(), v.clone()));
        }
        Ok(out)
    }

    pub(crate) fn commit(&self, ops: &[TableCommit<'_>]) -> Result<(), StoreError> {
        let mut guard = self
            .tables
            .write()
            .map_err(|_| StoreError::Backend("memory store lock poisoned".to_owned()))?;
        for op in ops {
            let map = guard.entry(op.table).or_default();
            if op.mutation.clear {
                map.clear();
            }
            for key in &op.mutation.deletes {
                map.remove(key);
            }
            for (key, val) in &op.mutation.upserts {
                map.insert(key.clone(), val.clone());
            }
        }
        Ok(())
    }
}
