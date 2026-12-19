//! Native `redb` ACID storage backend (iOS / visionOS / macOS / Linux).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use redb::{Database, ReadableTable, TableDefinition, TableError};

use super::{KvRows, TableCommit};
use crate::error::StoreError;

pub(crate) struct NativeRedb {
    db: Arc<Database>,
}

struct OpenDbEntry {
    db: Weak<Database>,
    tables: BTreeSet<&'static str>,
}

static OPEN_DATABASES: OnceLock<Mutex<BTreeMap<PathBuf, OpenDbEntry>>> = OnceLock::new();

fn table_def(name: &'static str) -> TableDefinition<'static, &'static [u8], &'static [u8]> {
    TableDefinition::new(name)
}

fn map_redb<E: core::fmt::Display>(err: E) -> StoreError {
    StoreError::Backend(err.to_string())
}

fn open_shared_database(
    path: &Path,
    tables: &[&'static str],
) -> Result<(Arc<Database>, bool), StoreError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| StoreError::Io(e.to_string()))?;
    }
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let registry = OPEN_DATABASES.get_or_init(|| Mutex::new(BTreeMap::new()));
    let mut guard = registry
        .lock()
        .map_err(|e| StoreError::Backend(e.to_string()))?;
    guard.retain(|_, entry| entry.db.strong_count() > 0);
    if let Some(entry) = guard.get(&canonical)
        && let Some(existing) = entry.db.upgrade()
    {
        let missing_table = tables.iter().any(|name| !entry.tables.contains(name));
        return Ok((existing, missing_table));
    }
    let db = Arc::new(Database::create(path).map_err(map_redb)?);
    let canonical_after = fs::canonicalize(path).unwrap_or(canonical);
    guard.insert(
        canonical_after,
        OpenDbEntry {
            db: Arc::downgrade(&db),
            tables: BTreeSet::new(),
        },
    );
    Ok((db, true))
}

fn record_initialized_tables(path: &Path, tables: &[&'static str]) -> Result<(), StoreError> {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let registry = OPEN_DATABASES.get_or_init(|| Mutex::new(BTreeMap::new()));
    let mut guard = registry
        .lock()
        .map_err(|e| StoreError::Backend(e.to_string()))?;
    if let Some(entry) = guard.get_mut(&canonical) {
        entry.tables.extend(tables.iter().copied());
    }
    Ok(())
}

impl NativeRedb {
    pub(crate) fn open(path: &Path, tables: &[&'static str]) -> Result<Self, StoreError> {
        let (db, needs_init) = open_shared_database(path, tables)?;
        if needs_init {
            let write_txn = db.begin_write().map_err(map_redb)?;
            for &name in tables {
                let _ = write_txn.open_table(table_def(name)).map_err(map_redb)?;
            }
            write_txn.commit().map_err(map_redb)?;
            record_initialized_tables(path, tables)?;
        }
        Ok(Self { db })
    }

    pub(crate) fn get(
        &self,
        table: &'static str,
        key: &[u8],
    ) -> Result<Option<Vec<u8>>, StoreError> {
        let read_txn = self.db.begin_read().map_err(map_redb)?;
        let tbl = match read_txn.open_table(table_def(table)) {
            Ok(t) => t,
            Err(TableError::TableDoesNotExist(_)) => return Ok(None),
            Err(err) => return Err(map_redb(err)),
        };
        let guard = tbl.get(key).map_err(map_redb)?;
        Ok(guard.map(|g| g.value().to_vec()))
    }

    pub(crate) fn list_all(&self, table: &'static str) -> Result<KvRows, StoreError> {
        let read_txn = self.db.begin_read().map_err(map_redb)?;
        let tbl = match read_txn.open_table(table_def(table)) {
            Ok(t) => t,
            Err(TableError::TableDoesNotExist(_)) => return Ok(Vec::new()),
            Err(err) => return Err(map_redb(err)),
        };
        let mut out = Vec::new();
        for item in tbl.iter().map_err(map_redb)? {
            let (k, v) = item.map_err(map_redb)?;
            out.push((k.value().to_vec(), v.value().to_vec()));
        }
        Ok(out)
    }

    pub(crate) fn list_prefix(
        &self,
        table: &'static str,
        prefix: &[u8],
    ) -> Result<KvRows, StoreError> {
        let read_txn = self.db.begin_read().map_err(map_redb)?;
        let tbl = match read_txn.open_table(table_def(table)) {
            Ok(t) => t,
            Err(TableError::TableDoesNotExist(_)) => return Ok(Vec::new()),
            Err(err) => return Err(map_redb(err)),
        };
        let mut out = Vec::new();
        for item in tbl.range(prefix..).map_err(map_redb)? {
            let (k, v) = item.map_err(map_redb)?;
            let kb = k.value();
            if !kb.starts_with(prefix) {
                break;
            }
            out.push((kb.to_vec(), v.value().to_vec()));
        }
        Ok(out)
    }

    pub(crate) fn commit(&self, ops: &[TableCommit<'_>]) -> Result<(), StoreError> {
        let write_txn = self.db.begin_write().map_err(map_redb)?;
        for op in ops {
            let def = table_def(op.table);
            if op.mutation.clear {
                let _ = write_txn.delete_table(def).map_err(map_redb)?;
            }
            let mut tbl = write_txn.open_table(def).map_err(map_redb)?;
            for key in &op.mutation.deletes {
                let _ = tbl.remove(key.as_slice()).map_err(map_redb)?;
            }
            for (key, val) in &op.mutation.upserts {
                let _ = tbl
                    .insert(key.as_slice(), val.as_slice())
                    .map_err(map_redb)?;
            }
        }
        write_txn.commit().map_err(map_redb)?;
        Ok(())
    }
}
