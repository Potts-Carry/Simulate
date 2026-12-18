//! Durable user data store (`Application Support/flightdeck-user.redb`) with Loro CRDT
//! tables and strictly isolated `local_only_state` (ATC filing status, local pack manifests).

use crate::backend::{KvBackend, TableCommit};
use crate::error::StoreError;
use crate::schema::{
    LoroPendingOp, META_SCHEMA_VERSION_KEY, TABLE_LOCAL_ONLY_STATE, TABLE_LORO_PENDING_OPS,
    TABLE_LORO_SNAPSHOTS, TABLE_LORO_SYNC_CURSOR, TABLE_META, USER_SCHEMA_VERSION, USER_TABLES,
    UserWriteBatch, decode_op_key, decode_pair_key, encode_op_key, encode_op_prefix,
    encode_pair_key,
};

/// Durable ACID store for pilot profiles, aircraft fleet, flight plan drafts, and local state.
///
/// Unlike [`crate::CacheStore`], [`UserStore`] refuses to wipe data on schema mismatch.
pub struct UserStore {
    backend: KvBackend,
}

impl UserStore {
    /// Opens or creates a native `redb` user store at `path`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::SchemaMismatch`] if the existing database has a different schema
    /// version (preserving user data for an explicit migration).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self, StoreError> {
        let backend = KvBackend::open_redb(path.as_ref(), &USER_TABLES)?;
        let store = Self { backend };
        store.verify_or_init_schema()?;
        Ok(store)
    }

    /// Creates an in-memory user store (used on `wasm32` and in tests).
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] if initialization fails.
    pub fn in_memory() -> Result<Self, StoreError> {
        let store = Self {
            backend: KvBackend::in_memory(&USER_TABLES)?,
        };
        store.verify_or_init_schema()?;
        Ok(store)
    }

    fn verify_or_init_schema(&self) -> Result<(), StoreError> {
        match self.backend.get(TABLE_META, META_SCHEMA_VERSION_KEY)? {
            Some(bytes) => {
                let arr: [u8; 4] = bytes.as_slice().try_into().map_err(|_| {
                    StoreError::CorruptSnapshot("invalid user schema_version".to_owned())
                })?;
                let found = u32::from_be_bytes(arr);
                if found != USER_SCHEMA_VERSION {
                    return Err(StoreError::SchemaMismatch {
                        found,
                        expected: USER_SCHEMA_VERSION,
                    });
                }
                Ok(())
            }
            None => {
                let mut batch = UserWriteBatch::default();
                batch.meta.put(
                    META_SCHEMA_VERSION_KEY.to_vec(),
                    USER_SCHEMA_VERSION.to_be_bytes().to_vec(),
                );
                self.apply_batch(&batch)
            }
        }
    }

    /// Commits all staged user mutations in a single ACID transaction.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on transaction failure.
    pub fn apply_batch(&self, batch: &UserWriteBatch) -> Result<(), StoreError> {
        let ops = [
            TableCommit {
                table: TABLE_META,
                mutation: &batch.meta,
            },
            TableCommit {
                table: TABLE_LORO_SNAPSHOTS,
                mutation: &batch.loro_snapshots,
            },
            TableCommit {
                table: TABLE_LORO_PENDING_OPS,
                mutation: &batch.loro_pending_ops,
            },
            TableCommit {
                table: TABLE_LORO_SYNC_CURSOR,
                mutation: &batch.loro_sync_cursor,
            },
            TableCommit {
                table: TABLE_LOCAL_ONLY_STATE,
                mutation: &batch.local_only_state,
            },
        ];
        self.backend.commit(&ops)
    }

    /// Reads the stored Loro snapshot bytes for `(user_id, doc_id)`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn get_loro_snapshot(
        &self,
        user_id: &str,
        doc_id: &str,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        self.backend
            .get(TABLE_LORO_SNAPSHOTS, &encode_pair_key(user_id, doc_id))
    }

    /// Writes the Loro snapshot bytes for `(user_id, doc_id)`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on commit failure.
    pub fn put_loro_snapshot(
        &self,
        user_id: &str,
        doc_id: &str,
        snapshot: Vec<u8>,
    ) -> Result<(), StoreError> {
        let mut batch = UserWriteBatch::default();
        batch
            .loro_snapshots
            .put(encode_pair_key(user_id, doc_id), snapshot);
        self.apply_batch(&batch)
    }

    /// Appends one unsynced Loro op at `(user_id, doc_id, seq)`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on commit failure.
    pub fn append_loro_pending_op(
        &self,
        user_id: &str,
        doc_id: &str,
        seq: u64,
        payload: Vec<u8>,
    ) -> Result<(), StoreError> {
        let mut batch = UserWriteBatch::default();
        batch
            .loro_pending_ops
            .put(encode_op_key(user_id, doc_id, seq), payload);
        self.apply_batch(&batch)
    }

    /// Lists all pending Loro ops for `(user_id, doc_id)` ordered by ascending `seq`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn list_loro_pending_ops(
        &self,
        user_id: &str,
        doc_id: &str,
    ) -> Result<Vec<LoroPendingOp>, StoreError> {
        let prefix = encode_op_prefix(user_id, doc_id);
        let rows = self.backend.list_prefix(TABLE_LORO_PENDING_OPS, &prefix)?;
        Ok(rows
            .into_iter()
            .filter_map(|(k, payload)| {
                decode_op_key(&k).map(|(_, _, seq)| LoroPendingOp { seq, payload })
            })
            .collect())
    }

    /// Deletes acknowledged pending ops with `seq <= ack_seq` for `(user_id, doc_id)`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on read or commit failure.
    pub fn prune_loro_pending_ops_up_to(
        &self,
        user_id: &str,
        doc_id: &str,
        ack_seq: u64,
    ) -> Result<usize, StoreError> {
        let prefix = encode_op_prefix(user_id, doc_id);
        let rows = self.backend.list_prefix(TABLE_LORO_PENDING_OPS, &prefix)?;
        let mut batch = UserWriteBatch::default();
        let mut removed = 0_usize;
        for (k, _) in rows {
            if let Some((_, _, seq)) = decode_op_key(&k)
                && seq <= ack_seq
            {
                batch.loro_pending_ops.delete(k);
                removed = removed.wrapping_add(1);
            }
        }
        if removed > 0 {
            self.apply_batch(&batch)?;
        }
        Ok(removed)
    }

    /// Reads the sync cursor payload for `(user_id, doc_id)`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn get_loro_sync_cursor(
        &self,
        user_id: &str,
        doc_id: &str,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        self.backend
            .get(TABLE_LORO_SYNC_CURSOR, &encode_pair_key(user_id, doc_id))
    }

    /// Stores the sync cursor payload for `(user_id, doc_id)`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on commit failure.
    pub fn put_loro_sync_cursor(
        &self,
        user_id: &str,
        doc_id: &str,
        cursor: Vec<u8>,
    ) -> Result<(), StoreError> {
        let mut batch = UserWriteBatch::default();
        batch
            .loro_sync_cursor
            .put(encode_pair_key(user_id, doc_id), cursor);
        self.apply_batch(&batch)
    }

    /// Reads a non-CRDT local/authoritative record from `local_only_state`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn get_local_state(
        &self,
        namespace: &str,
        key: &str,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        self.backend
            .get(TABLE_LOCAL_ONLY_STATE, &encode_pair_key(namespace, key))
    }

    /// Writes a non-CRDT local/authoritative record into `local_only_state`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on commit failure.
    pub fn put_local_state(
        &self,
        namespace: &str,
        key: &str,
        value: Vec<u8>,
    ) -> Result<(), StoreError> {
        let mut batch = UserWriteBatch::default();
        batch
            .local_only_state
            .put(encode_pair_key(namespace, key), value);
        self.apply_batch(&batch)
    }

    /// Deletes a record from `local_only_state`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on commit failure.
    pub fn delete_local_state(&self, namespace: &str, key: &str) -> Result<(), StoreError> {
        let mut batch = UserWriteBatch::default();
        batch
            .local_only_state
            .delete(encode_pair_key(namespace, key));
        self.apply_batch(&batch)
    }

    /// Lists all `(key, value)` entries under `namespace` in `local_only_state`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn list_local_namespace(
        &self,
        namespace: &str,
    ) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
        let prefix = encode_pair_key(namespace, "");
        let rows = self.backend.list_prefix(TABLE_LOCAL_ONLY_STATE, &prefix)?;
        Ok(rows
            .into_iter()
            .filter_map(|(k, v)| {
                decode_pair_key(&k)
                    .filter(|(ns, _)| ns == namespace)
                    .map(|(_, key)| (key, v))
            })
            .collect())
    }

    /// Stages a `local_only_state` upsert into `batch`.
    pub fn stage_local_state(
        batch: &mut UserWriteBatch,
        namespace: &str,
        key: &str,
        value: Vec<u8>,
    ) {
        batch
            .local_only_state
            .put(encode_pair_key(namespace, key), value);
    }

    /// Stages a `local_only_state` deletion into `batch`.
    pub fn stage_local_state_delete(batch: &mut UserWriteBatch, namespace: &str, key: &str) {
        batch
            .local_only_state
            .delete(encode_pair_key(namespace, key));
    }

    /// Exports all user tables into a portable snapshot byte buffer (for WASM OPFS/IndexedDB).
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on read or encoding failure.
    pub fn export_bytes(&self) -> Result<Vec<u8>, StoreError> {
        self.backend.export_snapshot_bytes(&USER_TABLES)
    }

    /// Imports a snapshot byte buffer and validates [`USER_SCHEMA_VERSION`] without silent wipe.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] if `bytes` is malformed or has an incompatible schema version.
    pub fn import_bytes(&self, bytes: &[u8]) -> Result<(), StoreError> {
        self.backend.import_snapshot_bytes(&USER_TABLES, bytes)?;
        self.verify_or_init_schema()
    }
}
