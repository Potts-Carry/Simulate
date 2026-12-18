//! Cross-platform storage backend abstraction (`redb` on native, `BTreeMap` on `wasm32`).

pub mod memory;
#[cfg(not(target_arch = "wasm32"))]
pub mod native;

use std::collections::BTreeMap;

use crate::error::StoreError;
use crate::schema::TableMutation;

const SNAPSHOT_MAGIC: &[u8; 4] = b"FDS1";

/// Owned `(key, value)` row pairs returned from backend table scans.
pub(crate) type KvRows = Vec<(Vec<u8>, Vec<u8>)>;

/// One table's pending mutation within a single ACID commit.
pub(crate) struct TableCommit<'a> {
    pub table: &'static str,
    pub mutation: &'a TableMutation,
}

pub(crate) enum KvBackend {
    #[cfg(not(target_arch = "wasm32"))]
    Native(native::NativeRedb),
    Memory(memory::MemoryStore),
}

impl KvBackend {
    pub(crate) fn in_memory(tables: &[&'static str]) -> Result<Self, StoreError> {
        Ok(Self::Memory(memory::MemoryStore::new(tables)))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn open_redb(
        path: &std::path::Path,
        tables: &[&'static str],
    ) -> Result<Self, StoreError> {
        Ok(Self::Native(native::NativeRedb::open(path, tables)?))
    }

    pub(crate) fn get(
        &self,
        table: &'static str,
        key: &[u8],
    ) -> Result<Option<Vec<u8>>, StoreError> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native(db) => db.get(table, key),
            Self::Memory(mem) => mem.get(table, key),
        }
    }

    pub(crate) fn list_all(&self, table: &'static str) -> Result<KvRows, StoreError> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native(db) => db.list_all(table),
            Self::Memory(mem) => mem.list_all(table),
        }
    }

    pub(crate) fn list_prefix(
        &self,
        table: &'static str,
        prefix: &[u8],
    ) -> Result<KvRows, StoreError> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native(db) => db.list_prefix(table, prefix),
            Self::Memory(mem) => mem.list_prefix(table, prefix),
        }
    }

    pub(crate) fn commit(&self, ops: &[TableCommit<'_>]) -> Result<(), StoreError> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native(db) => db.commit(ops),
            Self::Memory(mem) => mem.commit(ops),
        }
    }

    pub(crate) fn export_snapshot_bytes(
        &self,
        tables: &[&'static str],
    ) -> Result<Vec<u8>, StoreError> {
        let mut out = Vec::from(SNAPSHOT_MAGIC.as_slice());
        let table_count = u32::try_from(tables.len())
            .map_err(|_| StoreError::Encode("too many tables".to_owned()))?;
        out.extend_from_slice(&table_count.to_be_bytes());
        for &table in tables {
            let rows = self.list_all(table)?;
            write_len_bytes(&mut out, table.as_bytes())?;
            let row_count = u32::try_from(rows.len())
                .map_err(|_| StoreError::Encode("too many rows".to_owned()))?;
            out.extend_from_slice(&row_count.to_be_bytes());
            for (k, v) in rows {
                write_len_bytes(&mut out, &k)?;
                write_len_bytes(&mut out, &v)?;
            }
        }
        Ok(out)
    }

    pub(crate) fn import_snapshot_bytes(
        &self,
        allowed_tables: &[&'static str],
        bytes: &[u8],
    ) -> Result<(), StoreError> {
        let decoded = decode_snapshot_bytes(bytes)?;
        let mut mutations: Vec<(&'static str, TableMutation)> = Vec::new();
        for &table in allowed_tables {
            let mut m = TableMutation {
                clear: true,
                ..TableMutation::default()
            };
            if let Some(rows) = decoded.get(table) {
                for (k, v) in rows {
                    m.put(k.clone(), v.clone());
                }
            }
            mutations.push((table, m));
        }
        let commits: Vec<TableCommit<'_>> = mutations
            .iter()
            .map(|(table, mutation)| TableCommit { table, mutation })
            .collect();
        self.commit(&commits)
    }
}

fn write_len_bytes(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), StoreError> {
    let len = u32::try_from(bytes.len())
        .map_err(|_| StoreError::Encode("entry exceeds u32 length".to_owned()))?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(bytes);
    Ok(())
}

fn read_u32(cursor: &mut &[u8]) -> Result<u32, StoreError> {
    let (head, rest) = cursor
        .split_at_checked(4)
        .ok_or_else(|| StoreError::CorruptSnapshot("unexpected EOF reading u32".to_owned()))?;
    *cursor = rest;
    let arr: [u8; 4] = head
        .try_into()
        .map_err(|_| StoreError::CorruptSnapshot("bad u32 width".to_owned()))?;
    Ok(u32::from_be_bytes(arr))
}

fn read_len_bytes(cursor: &mut &[u8]) -> Result<Vec<u8>, StoreError> {
    let len = usize::try_from(read_u32(cursor)?)
        .map_err(|_| StoreError::CorruptSnapshot("length overflows usize".to_owned()))?;
    let (chunk, rest) = cursor
        .split_at_checked(len)
        .ok_or_else(|| StoreError::CorruptSnapshot("unexpected EOF reading slice".to_owned()))?;
    *cursor = rest;
    Ok(chunk.to_vec())
}

type DecodedSnapshot = BTreeMap<String, KvRows>;

fn decode_snapshot_bytes(bytes: &[u8]) -> Result<DecodedSnapshot, StoreError> {
    let (magic, mut cursor) = bytes
        .split_at_checked(4)
        .ok_or_else(|| StoreError::CorruptSnapshot("snapshot header too short".to_owned()))?;
    if magic != SNAPSHOT_MAGIC {
        return Err(StoreError::CorruptSnapshot(
            "invalid snapshot magic header".to_owned(),
        ));
    }
    let table_count = read_u32(&mut cursor)?;
    let mut out = BTreeMap::new();
    for _ in 0..table_count {
        let name_bytes = read_len_bytes(&mut cursor)?;
        let table_name = String::from_utf8(name_bytes)
            .map_err(|_| StoreError::CorruptSnapshot("non-UTF-8 table name".to_owned()))?;
        let row_count = read_u32(&mut cursor)?;
        let mut rows = Vec::new();
        for _ in 0..row_count {
            let k = read_len_bytes(&mut cursor)?;
            let v = read_len_bytes(&mut cursor)?;
            rows.push((k, v));
        }
        out.insert(table_name, rows);
    }
    if !cursor.is_empty() {
        return Err(StoreError::CorruptSnapshot(
            "trailing bytes after snapshot payload".to_owned(),
        ));
    }
    Ok(out)
}
