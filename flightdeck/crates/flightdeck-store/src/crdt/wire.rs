//! Encrypted `doc-sync` wire push/pull helpers over [`UserStore`] (`XChaCha20-Poly1305` + Base64).

use serde_json::Value as JsonValue;

use super::{ServerSyncOp, SyncOpEnvelope, SyncPullResponse};
use crate::e2ee::{self, E2eeKeyMaterial, EnvelopeKind};
use crate::error::StoreError;
use crate::schema::{UserWriteBatch, encode_pair_key};
use crate::sync_wire::{
    DocSyncWireOp, DocSyncWirePull, DocSyncWirePush, decode_base64, encode_base64,
};
use crate::user_store::UserStore;

impl UserStore {
    /// Returns the stored weak `ETag` cursor for `(user_id, doc_id)`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on database read or decode failure.
    pub fn get_sync_cursor_etag(
        &self,
        user_id: &str,
        doc_id: &str,
    ) -> Result<Option<String>, StoreError> {
        Ok(self.load_cursor_struct(user_id, doc_id)?.etag)
    }

    /// Returns the number of locally queued unacknowledged ops for `(user_id, doc_id)`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on database read failure.
    pub fn pending_op_count(&self, user_id: &str, doc_id: &str) -> Result<usize, StoreError> {
        Ok(self.list_loro_pending_ops(user_id, doc_id)?.len())
    }

    /// Updates the stored `ETag` after receiving `304 Not Modified`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on read or write failure.
    pub fn record_not_modified(
        &self,
        user_id: &str,
        doc_id: &str,
        header_etag: Option<&str>,
    ) -> Result<(), StoreError> {
        let Some(tag) = header_etag.filter(|t| !t.is_empty()) else {
            return Ok(());
        };
        let mut cursor = self.load_cursor_struct(user_id, doc_id)?;
        if cursor.etag.as_deref() == Some(tag) {
            return Ok(());
        }
        cursor.etag = Some(tag.to_owned());
        let cursor_bytes =
            serde_json::to_vec(&cursor).map_err(|err| StoreError::Encode(err.to_string()))?;
        let mut batch = UserWriteBatch::default();
        batch
            .loro_sync_cursor
            .put(encode_pair_key(user_id, doc_id), cursor_bytes);
        self.apply_batch(&batch)
    }

    /// Builds an E2EE-encrypted [`DocSyncWirePush`] for `POST /v1/sync/docs/{doc_id}`.
    ///
    /// Every op payload and optional compacted snapshot is sealed with `XChaCha20-Poly1305`
    /// using the per-`(user_id, doc_id)` `HKDF-SHA256` subkey and strict AAD binding.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] if database reads, encryption, or encoding fail.
    pub fn build_encrypted_wire_push(
        &self,
        user_id: &str,
        doc_id: &str,
        key: &E2eeKeyMaterial,
        include_compact_snapshot: bool,
    ) -> Result<DocSyncWirePush, StoreError> {
        let cursor = self.load_cursor_struct(user_id, doc_id)?;
        let pending = self.list_loro_pending_ops(user_id, doc_id)?;
        let mut ops = Vec::with_capacity(pending.len());
        for entry in pending {
            if let Ok(env) = serde_json::from_slice::<SyncOpEnvelope>(&entry.payload) {
                let sealed = e2ee::encrypt(
                    key,
                    user_id,
                    doc_id,
                    EnvelopeKind::Op,
                    &env.op_id,
                    &env.payload,
                )?;
                ops.push(DocSyncWireOp {
                    op_id: env.op_id,
                    payload_b64: encode_base64(&sealed),
                });
            }
        }
        let compact_snapshot_b64 = if include_compact_snapshot {
            match self.get_loro_snapshot(user_id, doc_id)? {
                Some(snap) if !snap.is_empty() => {
                    let sealed =
                        e2ee::encrypt(key, user_id, doc_id, EnvelopeKind::Snapshot, "", &snap)?;
                    Some(encode_base64(&sealed))
                }
                _ => None,
            }
        } else {
            None
        };
        Ok(DocSyncWirePush {
            doc_id: doc_id.to_owned(),
            since_seq: cursor.server_seq,
            ops,
            compact_snapshot_b64,
        })
    }

    /// Strictly decrypts an E2EE [`DocSyncWirePull`] response and applies it atomically into Loro.
    ///
    /// Rejects plaintext, wrong `key_id`, or tampered AAD before modifying local state.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::KeyMismatch`], [`StoreError::Crypto`], or storage errors.
    pub fn apply_encrypted_wire_pull(
        &self,
        user_id: &str,
        wire: &DocSyncWirePull,
        header_etag: Option<&str>,
        key: &E2eeKeyMaterial,
    ) -> Result<JsonValue, StoreError> {
        let snapshot = match wire.snapshot_b64.as_deref() {
            Some(b64) if !b64.is_empty() => {
                let envelope = decode_base64(b64)?;
                Some(e2ee::decrypt(
                    key,
                    user_id,
                    &wire.doc_id,
                    EnvelopeKind::Snapshot,
                    "",
                    &envelope,
                )?)
            }
            _ => None,
        };
        let mut ops = Vec::with_capacity(wire.ops.len());
        for server_op in &wire.ops {
            let envelope = decode_base64(&server_op.payload_b64)?;
            let plaintext = e2ee::decrypt(
                key,
                user_id,
                &wire.doc_id,
                EnvelopeKind::Op,
                &server_op.op_id,
                &envelope,
            )?;
            ops.push(ServerSyncOp {
                server_seq: server_op.server_seq,
                op_id: server_op.op_id.clone(),
                payload: plaintext,
            });
        }
        let etag = header_etag
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .or_else(|| wire.etag.clone());
        let pull = SyncPullResponse {
            doc_id: wire.doc_id.clone(),
            server_seq: wire.server_seq,
            snapshot,
            ops,
            etag,
        };
        self.apply_sync_pull(user_id, &pull)
    }
}
