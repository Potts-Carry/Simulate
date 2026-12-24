//! Session-level E2EE `doc-sync` orchestration (`DocSyncPlanner` + `XChaCha20-Poly1305` + Loro).
//!
//! Plaintext sync is strictly forbidden: `mode == "sync"` pushes require a loaded 32-byte SMK
//! in volatile memory (never written to `redb`), and incoming responses are strictly decrypted
//! and AAD-verified before merging into Loro or projecting into `NS_FPL_DRAFTS`.

use std::collections::BTreeMap;

#[cfg(not(target_arch = "wasm32"))]
use flightdeck_ownship::error::FlightDeckError;
#[cfg(not(target_arch = "wasm32"))]
use flightdeck_store::{DocSyncWirePull, E2eeKeyMaterial, StoreError};
#[cfg(not(target_arch = "wasm32"))]
use serde_json::json;

use super::FlightDeckSession;
#[cfg(not(target_arch = "wasm32"))]
use crate::user_repo::crdt_sync;

impl FlightDeckSession {
    /// Installs a 32-byte Sync Master Key (SMK) in volatile memory and marks planner key-ready.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_doc_sync_master_key(&mut self, smk: [u8; 32]) {
        self.cockpit_feed.derive_key_from_smk(&smk);
        self.doc_sync_key = Some(E2eeKeyMaterial::from_smk(smk));
        self.doc_sync.set_key_ready(true);
    }

    /// Drops (zeroizes) the active SMK from volatile memory and re-arms bootstrap probing.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn clear_doc_sync_master_key(&mut self) {
        self.cockpit_feed.clear_derived_key();
        self.doc_sync_key = None;
        self.doc_sync.set_key_ready(false);
    }

    /// Dynamically registers `doc_id` (e.g., `"missions"`, `"op:<id>"`) with the sync planner.
    pub fn register_doc_sync_doc(&mut self, doc_id: &str) -> bool {
        self.doc_sync.register_doc(doc_id)
    }

    /// Marks `doc_id` locally modified at `now_utc_s` (debounced by `DocSyncPlanner`).
    pub fn mark_doc_sync_dirty(&mut self, doc_id: &str, now_utc_s: i64) {
        self.doc_sync.mark_dirty(doc_id, now_utc_s);
    }

    /// Clears background pull cooldowns on app foregrounding or network recovery.
    pub fn notify_doc_sync_foreground(&mut self) {
        self.doc_sync.notify_foreground_or_reconnect();
    }

    /// Plans the next batch of bootstrap-probe or encrypted sync actions as JSON.
    #[must_use]
    pub fn plan_doc_sync_json(
        &mut self,
        user_id: &str,
        now_utc_s: i64,
        auth_ok: bool,
        online: bool,
    ) -> String {
        self.doc_sync.notify_auth_changed(auth_ok);
        #[cfg(not(target_arch = "wasm32"))]
        let mut pending = BTreeMap::new();
        #[cfg(target_arch = "wasm32")]
        let pending = BTreeMap::new();
        #[cfg(not(target_arch = "wasm32"))]
        let mut etags = BTreeMap::new();
        #[cfg(target_arch = "wasm32")]
        let etags = BTreeMap::new();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(store) = &self.user_store {
            let slug = crdt_sync::sync_user_key(user_id);
            for doc_id in self.doc_sync.docs() {
                let count = store.pending_op_count(&slug, doc_id).unwrap_or(0);
                pending.insert(doc_id.clone(), count);
                let tag = store.get_sync_cursor_etag(&slug, doc_id).ok().flatten();
                etags.insert(doc_id.clone(), tag);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = user_id;
        let actions = self
            .doc_sync
            .plan(now_utc_s, auth_ok, online, &pending, &etags);
        serde_json::to_string(&actions).unwrap_or_else(|_| "[]".to_owned())
    }

    /// Builds the HTTP request body JSON for `POST /v1/sync/docs/{doc_id}`.
    ///
    /// - `mode == "bootstrap_probe"`: returns a read-only empty probe payload (`since_seq = 0, ops = []`).
    /// - `mode == "sync"`: requires a loaded SMK and returns an E2EE-encrypted `DocSyncWirePush`.
    ///
    /// # Errors
    ///
    /// Returns [`FlightDeckError::Airmass`] if `UserStore` is closed, SMK is absent, or crypto fails.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn build_doc_sync_push_wire_json(
        &self,
        user_id: &str,
        doc_id: &str,
        mode: &str,
        include_compact_snapshot: bool,
    ) -> Result<String, FlightDeckError> {
        if mode == "bootstrap_probe" {
            return Ok(json!({
                "doc_id": doc_id,
                "since_seq": 0,
                "ops": []
            })
            .to_string());
        }
        let Some(store) = &self.user_store else {
            return Err(FlightDeckError::Airmass {
                reason: "UserStore is not open".to_owned(),
            });
        };
        let Some(key) = &self.doc_sync_key else {
            return Err(FlightDeckError::Airmass {
                reason: StoreError::MissingSyncKey.to_string(),
            });
        };
        let slug = crdt_sync::sync_user_key(user_id);
        crdt_sync::seed_loro_from_local_if_empty(store, &slug, doc_id).map_err(store_err)?;
        let push = store
            .build_encrypted_wire_push(&slug, doc_id, key, include_compact_snapshot)
            .map_err(store_err)?;
        serde_json::to_string(&push).map_err(|err| FlightDeckError::Airmass {
            reason: format!("encode DocSyncWirePush failed: {err}"),
        })
    }

    /// Applies a raw HTTP response from `POST /v1/sync/docs/{doc_id}` into the planner and Loro.
    ///
    /// # Errors
    ///
    /// Returns [`FlightDeckError::Airmass`] when a `200` response is malformed or fails decryption
    /// for a reason other than [`StoreError::KeyMismatch`].
    #[cfg(not(target_arch = "wasm32"))]
    #[allow(clippy::too_many_arguments)]
    pub fn apply_doc_sync_http_response_json(
        &mut self,
        user_id: &str,
        doc_id: &str,
        mode: &str,
        http_status: u16,
        body_utf8: &str,
        etag: Option<&str>,
        retry_after_s: Option<u64>,
        now_utc_s: i64,
    ) -> Result<String, FlightDeckError> {
        if mode == "bootstrap_probe" {
            return self.apply_probe_response(
                doc_id,
                http_status,
                body_utf8,
                retry_after_s,
                now_utc_s,
            );
        }
        if http_status == 304 {
            if let Some(store) = &self.user_store {
                let slug = crdt_sync::sync_user_key(user_id);
                drop(store.record_not_modified(&slug, doc_id, etag));
            }
            self.doc_sync
                .record_success(doc_id, now_utc_s, true, 0, false);
            return Ok(json!({
                "changed": false,
                "doc_id": doc_id,
                "status": "not_modified",
            })
            .to_string());
        }
        if http_status != 200 {
            self.doc_sync
                .record_http_error(doc_id, http_status, retry_after_s, now_utc_s);
            return Ok(json!({
                "changed": false,
                "doc_id": doc_id,
                "status": "error",
                "http_status": http_status,
            })
            .to_string());
        }
        self.apply_sync_ok_response(user_id, doc_id, body_utf8, etag, now_utc_s)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_probe_response(
        &mut self,
        doc_id: &str,
        http_status: u16,
        body_utf8: &str,
        retry_after_s: Option<u64>,
        now_utc_s: i64,
    ) -> Result<String, FlightDeckError> {
        if http_status != 200 {
            self.doc_sync
                .record_http_error(doc_id, http_status, retry_after_s, now_utc_s);
            return Ok(json!({
                "changed": false,
                "doc_id": doc_id,
                "status": "error",
                "http_status": http_status,
            })
            .to_string());
        }
        let wire: DocSyncWirePull =
            serde_json::from_str(body_utf8).map_err(|err| FlightDeckError::Airmass {
                reason: format!("decode probe response failed: {err}"),
            })?;
        let remote_key_id = wire.probe_remote_key_id_hex();
        let action_required =
            self.doc_sync
                .record_probe_result(doc_id, wire.server_seq, remote_key_id.clone());
        Ok(json!({
            "changed": false,
            "doc_id": doc_id,
            "status": "probed",
            "server_seq": wire.server_seq,
            "action_required": action_required,
            "remote_key_id": remote_key_id,
        })
        .to_string())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_sync_ok_response(
        &mut self,
        user_id: &str,
        doc_id: &str,
        body_utf8: &str,
        etag: Option<&str>,
        now_utc_s: i64,
    ) -> Result<String, FlightDeckError> {
        let Some(store) = &self.user_store else {
            return Err(FlightDeckError::Airmass {
                reason: "UserStore is not open".to_owned(),
            });
        };
        let Some(key) = &self.doc_sync_key else {
            return Err(FlightDeckError::Airmass {
                reason: StoreError::MissingSyncKey.to_string(),
            });
        };
        let wire: DocSyncWirePull =
            serde_json::from_str(body_utf8).map_err(|err| FlightDeckError::Airmass {
                reason: format!("decode DocSyncWirePull failed: {err}"),
            })?;
        let slug = crdt_sync::sync_user_key(user_id);
        let applied_ops = wire.ops.len();
        let merged = match store.apply_encrypted_wire_pull(&slug, &wire, etag, key) {
            Ok(m) => m,
            Err(StoreError::KeyMismatch { remote_key_id, .. }) => {
                self.doc_sync
                    .record_key_mismatch(Some(remote_key_id.clone()));
                return Ok(json!({
                    "changed": false,
                    "doc_id": doc_id,
                    "status": "key_mismatch",
                    "action_required": "import_smk",
                    "remote_key_id": remote_key_id,
                })
                .to_string());
            }
            Err(other) => return Err(store_err(other)),
        };
        let changed = crdt_sync::project_loro_to_fpl_cache(store, &slug, doc_id, &merged)
            .map_err(store_err)?;
        let compacted = wire.snapshot_b64.is_some();
        self.doc_sync
            .record_success(doc_id, now_utc_s, false, applied_ops, compacted);
        Ok(json!({
            "changed": changed,
            "doc_id": doc_id,
            "status": "synced",
            "server_seq": wire.server_seq,
            "applied_ops": applied_ops,
        })
        .to_string())
    }

    /// Returns the compact JSON status summary of the document sync planner.
    #[must_use]
    pub fn doc_sync_status_json(&self) -> String {
        serde_json::to_string(&self.doc_sync.status_summary()).unwrap_or_else(|_| "{}".to_owned())
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn store_err(err: StoreError) -> FlightDeckError {
    FlightDeckError::Airmass {
        reason: err.to_string(),
    }
}
