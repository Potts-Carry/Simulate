//! Loro CRDT multi-device offline document sync over [`UserStore`] (`loro_snapshots`,
//! `loro_pending_ops`, `loro_sync_cursor`), strictly keeping ATC filing state in `local_only_state`.

use loro::{ExportMode, LoroDoc, LoroMap, LoroValue};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

#[cfg(not(target_arch = "wasm32"))]
mod wire;

use crate::error::StoreError;
use crate::schema::{UserWriteBatch, encode_op_key, encode_pair_key};
use crate::user_store::UserStore;

/// Local-only namespace holding authoritative ATC filing status (never stored in CRDT).
pub const NS_ATC_FILING: &str = "atc_filing_status";
/// Canonical document ID for shared mission drafts/plans.
pub const DOC_MISSIONS: &str = "missions";

/// Formats the canonical CRDT document identifier for a shared operation (`"op:<op_id>"`).
#[must_use]
pub fn operation_doc_id(op_id: &str) -> String {
    format!("op:{op_id}")
}

/// Partitioned Tier-2 CRDT document families supported by `UserStore`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncDocKind {
    /// Pilot profile & contact card.
    Profile,
    /// User aircraft fleet (`UserVehicle` map keyed by vehicle ID).
    Fleet,
    /// Editable ICAO flight plan drafts (`FlightPlanDraftRecord` map, zero ATC filing status).
    Plans,
    /// Shared mission packages (`"missions"`, never authoritative ATC filing or live leases).
    Missions,
    /// Year-partitioned digital pilot logbook (`"logbook:<year>"`).
    Logbook(u16),
}

impl SyncDocKind {
    /// Canonical server/client document identifier.
    #[must_use]
    pub fn doc_id(self) -> String {
        match self {
            Self::Profile => "profile".to_owned(),
            Self::Fleet => "fleet".to_owned(),
            Self::Plans => "plans".to_owned(),
            Self::Missions => DOC_MISSIONS.to_owned(),
            Self::Logbook(year) => format!("logbook:{year}"),
        }
    }
}

/// Persisted server sync watermark stored in `TABLE_LORO_SYNC_CURSOR`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncCursor {
    /// Highest server sequence number acknowledged for `(user_id, doc_id)`.
    pub server_seq: u64,
    /// Encoded Loro `VersionVector` bytes at `server_seq`.
    pub version_vector: Vec<u8>,
    /// Weak `ETag` returned by `POST /v1/sync/docs/{doc_id}`.
    pub etag: Option<String>,
}

/// Pending client op stored in `TABLE_LORO_PENDING_OPS` and uploaded on reconnect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncOpEnvelope {
    /// Idempotent client-generated operation identifier.
    pub op_id: String,
    /// Encoded Loro incremental update bytes.
    pub payload: Vec<u8>,
}

/// Request payload pushed by a client device to `POST /v1/sync/docs/{doc_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncPushRequest {
    /// Target document ID.
    pub doc_id: String,
    /// Last confirmed server sequence number.
    pub since_seq: u64,
    /// Locally queued offline ops awaiting server acknowledgement.
    pub ops: Vec<SyncOpEnvelope>,
    /// Optional compacted snapshot baseline.
    pub compact_snapshot: Option<Vec<u8>>,
}

/// Sequenced operation returned by `POST /v1/sync/docs/{doc_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerSyncOp {
    /// Server-assigned monotonic sequence number.
    pub server_seq: u64,
    /// Original client op ID (for idempotent dedup & pending-op cleanup).
    pub op_id: String,
    /// Opaque Loro update bytes.
    pub payload: Vec<u8>,
}

/// Delta response applied atomically to a device's local `UserStore`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncPullResponse {
    /// Target document ID.
    pub doc_id: String,
    /// Server head sequence number after applying the batch.
    pub server_seq: u64,
    /// Optional full compacted Loro snapshot baseline (present when `since_seq == 0`).
    pub snapshot: Option<Vec<u8>>,
    /// New remote operations ordered by ascending `server_seq`.
    pub ops: Vec<ServerSyncOp>,
    /// Optional weak `ETag` returned in response headers.
    pub etag: Option<String>,
}

impl UserStore {
    /// Loads the current [`LoroDoc`] for `(user_id, doc_id)` by importing `loro_snapshots`
    /// plus all unacknowledged `loro_pending_ops`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] if database reads or Loro binary decoding fails.
    pub fn load_loro_doc(&self, user_id: &str, doc_id: &str) -> Result<LoroDoc, StoreError> {
        let doc = LoroDoc::new();
        if let Some(snap_bytes) = self.get_loro_snapshot(user_id, doc_id)?
            && !snap_bytes.is_empty()
        {
            doc.import(&snap_bytes)
                .map_err(|err| StoreError::CorruptSnapshot(format!("loro snapshot: {err}")))?;
        }
        for pending in self.list_loro_pending_ops(user_id, doc_id)? {
            if let Ok(env) = serde_json::from_slice::<SyncOpEnvelope>(&pending.payload) {
                doc.import(&env.payload).map_err(|err| {
                    StoreError::CorruptSnapshot(format!("loro pending op: {err}"))
                })?;
            } else {
                doc.import(&pending.payload).map_err(|err| {
                    StoreError::CorruptSnapshot(format!("loro pending raw op: {err}"))
                })?;
            }
        }
        Ok(doc)
    }

    /// Mutates field entries at nested `LoroMap` `map_path`, commits an updated compacted snapshot
    /// and a queued [`SyncOpEnvelope`] to `loro_pending_ops` in a single ACID transaction, and
    /// returns the exported incremental Loro update bytes.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on invalid path, Loro commit/export error, or storage failure.
    pub fn mutate_loro_map_fields(
        &self,
        user_id: &str,
        doc_id: &str,
        map_path: &[&str],
        fields: &[(&str, JsonValue)],
        op_id: &str,
    ) -> Result<Vec<u8>, StoreError> {
        let doc = self.load_loro_doc(user_id, doc_id)?;
        let before_vv = doc.oplog_vv();

        let target_map = resolve_nested_map(&doc, map_path)?;
        for (k, val) in fields {
            insert_json_into_map(&target_map, k, val)?;
        }
        doc.commit();

        let delta = doc
            .export(ExportMode::updates(&before_vv))
            .map_err(|err| StoreError::Encode(format!("loro delta export: {err}")))?;
        let snapshot = doc
            .export(ExportMode::Snapshot)
            .map_err(|err| StoreError::Encode(format!("loro snapshot export: {err}")))?;

        let existing_ops = self.list_loro_pending_ops(user_id, doc_id)?;
        let next_seq = existing_ops
            .last()
            .map_or(1_u64, |last| last.seq.saturating_add(1));
        let env_bytes = serde_json::to_vec(&SyncOpEnvelope {
            op_id: op_id.to_owned(),
            payload: delta.clone(),
        })
        .map_err(|err| StoreError::Encode(err.to_string()))?;

        let mut batch = UserWriteBatch::default();
        batch
            .loro_snapshots
            .put(encode_pair_key(user_id, doc_id), snapshot);
        batch
            .loro_pending_ops
            .put(encode_op_key(user_id, doc_id, next_seq), env_bytes);
        self.apply_batch(&batch)?;
        Ok(delta)
    }

    /// Reads the merged JSON representation of `(user_id, doc_id)`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on read or decode failure.
    pub fn read_loro_doc_json(&self, user_id: &str, doc_id: &str) -> Result<JsonValue, StoreError> {
        let doc = self.load_loro_doc(user_id, doc_id)?;
        Ok(doc.get_deep_value().into())
    }

    /// Builds an incremental push request from stored `loro_sync_cursor` + `loro_pending_ops`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on database read or decode failure.
    pub fn build_sync_push(
        &self,
        user_id: &str,
        doc_id: &str,
    ) -> Result<SyncPushRequest, StoreError> {
        let cursor = self.load_cursor_struct(user_id, doc_id)?;
        let pending = self.list_loro_pending_ops(user_id, doc_id)?;
        let mut ops = Vec::with_capacity(pending.len());
        for entry in pending {
            if let Ok(env) = serde_json::from_slice::<SyncOpEnvelope>(&entry.payload) {
                ops.push(env);
            }
        }
        Ok(SyncPushRequest {
            doc_id: doc_id.to_owned(),
            since_seq: cursor.server_seq,
            ops,
            compact_snapshot: None,
        })
    }

    /// Applies remote snapshot & ops into the local [`LoroDoc`], acknowledges uploaded pending ops,
    /// advances `loro_sync_cursor`, and commits atomically in one `UserWriteBatch`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on invalid Loro bytes or commit failure.
    pub fn apply_sync_pull(
        &self,
        user_id: &str,
        response: &SyncPullResponse,
    ) -> Result<JsonValue, StoreError> {
        let doc_id = &response.doc_id;
        let doc = self.load_loro_doc(user_id, doc_id)?;
        if let Some(ref snap) = response.snapshot
            && !snap.is_empty()
        {
            doc.import(snap)
                .map_err(|err| StoreError::CorruptSnapshot(format!("remote snapshot: {err}")))?;
        }
        for op in &response.ops {
            if !op.payload.is_empty() {
                doc.import(&op.payload)
                    .map_err(|err| StoreError::CorruptSnapshot(format!("remote op: {err}")))?;
            }
        }

        let compacted = doc
            .export(ExportMode::Snapshot)
            .map_err(|err| StoreError::Encode(format!("loro compact export: {err}")))?;
        let cursor = SyncCursor {
            server_seq: response.server_seq,
            version_vector: doc.oplog_vv().encode(),
            etag: response.etag.clone(),
        };
        let cursor_bytes =
            serde_json::to_vec(&cursor).map_err(|err| StoreError::Encode(err.to_string()))?;

        let mut batch = UserWriteBatch::default();
        batch
            .loro_snapshots
            .put(encode_pair_key(user_id, doc_id), compacted);
        batch
            .loro_sync_cursor
            .put(encode_pair_key(user_id, doc_id), cursor_bytes);
        for pending in self.list_loro_pending_ops(user_id, doc_id)? {
            let acknowledged = serde_json::from_slice::<SyncOpEnvelope>(&pending.payload)
                .is_ok_and(|env| response.ops.iter().any(|r| r.op_id == env.op_id));
            if acknowledged {
                batch
                    .loro_pending_ops
                    .delete(encode_op_key(user_id, doc_id, pending.seq));
            }
        }
        self.apply_batch(&batch)?;
        Ok(doc.get_deep_value().into())
    }

    /// Writes authoritative ATC filing status strictly into `TABLE_LOCAL_ONLY_STATE` (never Loro).
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on commit failure.
    pub fn set_atc_filing_status(
        &self,
        user_id: &str,
        plan_id: &str,
        payload: Vec<u8>,
    ) -> Result<(), StoreError> {
        self.put_local_state(NS_ATC_FILING, &format!("{user_id}:{plan_id}"), payload)
    }

    /// Reads authoritative ATC filing status strictly from `TABLE_LOCAL_ONLY_STATE`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn get_atc_filing_status(
        &self,
        user_id: &str,
        plan_id: &str,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        self.get_local_state(NS_ATC_FILING, &format!("{user_id}:{plan_id}"))
    }

    pub(super) fn load_cursor_struct(
        &self,
        user_id: &str,
        doc_id: &str,
    ) -> Result<SyncCursor, StoreError> {
        match self.get_loro_sync_cursor(user_id, doc_id)? {
            Some(bytes) => serde_json::from_slice(&bytes)
                .map_err(|err| StoreError::CorruptSnapshot(err.to_string())),
            None => Ok(SyncCursor::default()),
        }
    }
}

fn resolve_nested_map(doc: &LoroDoc, map_path: &[&str]) -> Result<LoroMap, StoreError> {
    let Some((&root_name, rest)) = map_path.split_first() else {
        return Err(StoreError::Encode("empty CRDT map_path".to_owned()));
    };
    let mut current = doc.get_map(root_name);
    for &segment in rest {
        current = current
            .ensure_mergeable_map(segment)
            .map_err(|err| StoreError::Encode(format!("loro nested map `{segment}`: {err}")))?;
    }
    Ok(current)
}

fn insert_json_into_map(map: &LoroMap, key: &str, val: &JsonValue) -> Result<(), StoreError> {
    match val {
        JsonValue::Null => map.insert(key, LoroValue::Null),
        JsonValue::Bool(b) => map.insert(key, *b),
        JsonValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                map.insert(key, i)
            } else {
                map.insert(key, n.as_f64().unwrap_or(0.0))
            }
        }
        JsonValue::String(s) => map.insert(key, s.as_str()),
        JsonValue::Object(obj) => {
            let child = map
                .ensure_mergeable_map(key)
                .map_err(|err| StoreError::Encode(format!("loro submap `{key}`: {err}")))?;
            for (ck, cv) in obj {
                insert_json_into_map(&child, ck, cv)?;
            }
            Ok(())
        }
        JsonValue::Array(_) => map.insert(key, LoroValue::from(val.clone())),
    }
    .map_err(|err| StoreError::Encode(format!("loro insert `{key}`: {err}")))
}
