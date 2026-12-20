//! Pure, zero-I/O, deterministic `DocSyncPlanner` state machine with anti-split-brain
//! SMK bootstrap probing, debounced push, periodic pull, compaction triggers, and HTTP backoff.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Default Tier-2 CRDT documents synchronized for every signed-in user.
pub const DEFAULT_SYNC_DOCS: [&str; 3] = ["profile", "fleet", "plans"];
/// Reserved local-only namespace for authoritative ATC filing status (never synced via CRDT).
pub const RESERVED_LOCAL_ATC_FILING_NS: &str = "atc_filing_status";
/// Reserved local-only namespace prefix for live vehicle control leases (never synced via CRDT).
pub const RESERVED_LOCAL_CONTROL_LEASE_PREFIX: &str = "control_lease";

/// Returns `true` when `doc_id` is a permitted CRDT document identifier (non-empty and never
/// colliding with authoritative ATC filing or live vehicle control lease local-only state).
#[must_use]
pub fn is_valid_sync_doc_id(doc_id: &str) -> bool {
    let trimmed = doc_id.trim();
    !trimmed.is_empty()
        && trimmed != RESERVED_LOCAL_ATC_FILING_NS
        && !trimmed.starts_with(RESERVED_LOCAL_CONTROL_LEASE_PREFIX)
}
/// Local-edit debounce interval before pushing to `doc-sync` (`seconds`).
pub const DOC_SYNC_DEBOUNCE_SECS: i64 = 2;
/// Background pull cadence when no local edits are pending (`seconds`).
pub const DOC_SYNC_PULL_INTERVAL_SECS: i64 = 60;
/// Number of acknowledged/uploaded ops before attaching `compact_snapshot_b64`.
pub const DOC_SYNC_COMPACT_OP_THRESHOLD: usize = 32;

/// Key-availability lifecycle preventing split-brain SMK creation on secondary devices.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum DocSyncKeyState {
    /// Local SMK is installed in volatile memory; encrypted sync may proceed.
    Ready,
    /// No local SMK found; probe tracked docs on the cloud before generating a new key.
    #[default]
    NeedsBootstrapProbe,
    /// Every tracked doc probed empty (`server_seq == 0`); safe to create a fresh SMK once.
    CanCreateNewKey,
    /// Cloud already holds encrypted data while local SMK is missing or mismatched.
    NeedsKeyImport {
        /// Public 8-byte hex fingerprint read from the cloud envelope header, if present.
        remote_key_id: Option<String>,
    },
}

/// Distinguishes bootstrap key-existence probing from normal encrypted push/pull.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocSyncActionMode {
    /// Normal encrypted push/pull cycle (requires SMK).
    Sync,
    /// Read-only empty probe (`since_seq = 0, ops = []`) requiring no SMK.
    BootstrapProbe,
}

/// One network instruction emitted by [`DocSyncPlanner::plan`] for the thin platform HTTP shell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocSyncAction {
    /// Target document identifier (`"profile"`, `"fleet"`, `"plans"`, `"logbook:YYYY"`).
    pub doc_id: String,
    /// Whether this request is a read-only bootstrap probe or encrypted sync.
    pub mode: DocSyncActionMode,
    /// Optional weak `ETag` to send in `If-None-Match` (omitted when pushing local ops).
    pub if_none_match: Option<String>,
    /// True when the client should attach an encrypted `compact_snapshot_b64`.
    pub include_compact_snapshot: bool,
}

/// Compact diagnostic summary exposed to Swift / UI / FFI callers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocSyncStatusSummary {
    /// Current SMK lifecycle state (`"ready"`, `"needs_bootstrap_probe"`, `"can_create_new_key"`, `"needs_key_import"`).
    pub key_state: DocSyncKeyState,
    /// Optional remote `key_id` hex when import is required.
    pub remote_key_id: Option<String>,
    /// Tracked document count.
    pub doc_count: usize,
    /// Number of documents currently paused on auth failure (`401`/`403`).
    pub auth_paused_docs: usize,
    /// Number of documents currently marked dirty locally.
    pub dirty_docs: usize,
}

#[derive(Clone, Debug, Default)]
struct DocState {
    dirty_since_utc_s: Option<i64>,
    last_synced_utc_s: Option<i64>,
    backoff_until_utc_s: Option<i64>,
    consecutive_errors: u32,
    ops_since_compaction: usize,
    auth_paused: bool,
    last_status: &'static str,
}

/// Deterministic, zero-I/O planner driving `POST /v1/sync/docs/{doc_id}` across all platforms.
#[derive(Clone, Debug)]
pub struct DocSyncPlanner {
    docs: Vec<String>,
    key_state: DocSyncKeyState,
    probed_empty: BTreeSet<String>,
    states: BTreeMap<String, DocState>,
}

impl Default for DocSyncPlanner {
    fn default() -> Self {
        Self::new()
    }
}

impl DocSyncPlanner {
    /// Creates a planner tracking [`DEFAULT_SYNC_DOCS`] (`profile`, `fleet`, `plans`).
    #[must_use]
    pub fn new() -> Self {
        let docs = DEFAULT_SYNC_DOCS.iter().map(|d| (*d).to_owned()).collect();
        Self::with_docs(docs)
    }

    /// Creates a planner tracking a custom list of document IDs.
    #[must_use]
    pub fn with_docs(docs: Vec<String>) -> Self {
        let mut states = BTreeMap::new();
        for doc in &docs {
            states.insert(doc.clone(), DocState::default());
        }
        Self {
            docs,
            key_state: DocSyncKeyState::NeedsBootstrapProbe,
            probed_empty: BTreeSet::new(),
            states,
        }
    }

    /// Registered document IDs tracked by this planner (including dynamic `"missions"` / `"op:<id>"`).
    #[must_use]
    pub fn docs(&self) -> &[String] {
        &self.docs
    }

    /// Dynamically registers `doc_id` (e.g., `"missions"`, `"op:<id>"`) for sync planning.
    ///
    /// Returns `false` if `doc_id` is rejected as invalid/local-only (e.g. `atc_filing_status` or
    /// `control_lease*`) or was already registered.
    pub fn register_doc(&mut self, doc_id: &str) -> bool {
        if !is_valid_sync_doc_id(doc_id) || self.docs.iter().any(|d| d == doc_id) {
            return false;
        }
        self.docs.push(doc_id.to_owned());
        self.states.entry(doc_id.to_owned()).or_default();
        if self.key_state == DocSyncKeyState::CanCreateNewKey {
            self.key_state = DocSyncKeyState::NeedsBootstrapProbe;
        }
        true
    }

    /// Current anti-split-brain key lifecycle state.
    #[must_use]
    pub const fn key_state(&self) -> &DocSyncKeyState {
        &self.key_state
    }

    /// Updates whether the session currently holds a valid Sync Master Key (SMK).
    pub fn set_key_ready(&mut self, ready: bool) {
        if ready {
            self.key_state = DocSyncKeyState::Ready;
            self.probed_empty.clear();
            for st in self.states.values_mut() {
                st.auth_paused = false;
            }
        } else {
            self.key_state = DocSyncKeyState::NeedsBootstrapProbe;
            self.probed_empty.clear();
        }
    }

    /// Marks `doc_id` locally modified at `now_utc_s` (debounced before upload).
    pub fn mark_dirty(&mut self, doc_id: &str, now_utc_s: i64) {
        let entry = self.ensure_doc(doc_id);
        if entry.dirty_since_utc_s.is_none() {
            entry.dirty_since_utc_s = Some(now_utc_s);
        }
    }

    /// Clears pull cooldown on foregrounding or reconnect while preserving active error backoffs.
    pub fn notify_foreground_or_reconnect(&mut self) {
        for st in self.states.values_mut() {
            st.last_synced_utc_s = None;
        }
    }

    /// Clears `auth_paused` flags when the user signs in with fresh credentials.
    pub fn notify_auth_changed(&mut self, auth_ok: bool) {
        if auth_ok {
            for st in self.states.values_mut() {
                st.auth_paused = false;
                if st.last_status == "auth_paused" {
                    st.last_status = "idle";
                }
            }
        }
    }

    /// Records the result of a read-only bootstrap probe for `doc_id`.
    ///
    /// Returns `"import_smk"` if any remote doc already holds encrypted data, `"create_smk"`
    /// once all tracked docs are confirmed empty, or `"probing"` while more docs remain.
    pub fn record_probe_result(
        &mut self,
        doc_id: &str,
        server_seq: u64,
        remote_key_id: Option<String>,
    ) -> &'static str {
        if server_seq > 0 {
            self.key_state = DocSyncKeyState::NeedsKeyImport { remote_key_id };
            return "import_smk";
        }
        self.probed_empty.insert(doc_id.to_owned());
        let all_empty = self.docs.iter().all(|d| self.probed_empty.contains(d));
        if all_empty {
            self.key_state = DocSyncKeyState::CanCreateNewKey;
            "create_smk"
        } else {
            "probing"
        }
    }

    /// Transitions into [`DocSyncKeyState::NeedsKeyImport`] after detecting a `key_id` mismatch.
    pub fn record_key_mismatch(&mut self, remote_key_id: Option<String>) {
        self.key_state = DocSyncKeyState::NeedsKeyImport { remote_key_id };
    }

    /// Computes the next batch of sync or bootstrap-probe actions for `now_utc_s`.
    #[must_use]
    pub fn plan(
        &mut self,
        now_utc_s: i64,
        auth_ok: bool,
        online: bool,
        pending_ops_by_doc: &BTreeMap<String, usize>,
        etags_by_doc: &BTreeMap<String, Option<String>>,
    ) -> Vec<DocSyncAction> {
        if !online || !auth_ok {
            return Vec::new();
        }
        match self.key_state {
            DocSyncKeyState::CanCreateNewKey | DocSyncKeyState::NeedsKeyImport { .. } => Vec::new(),
            DocSyncKeyState::NeedsBootstrapProbe => self.plan_probes(now_utc_s),
            DocSyncKeyState::Ready => self.plan_sync(now_utc_s, pending_ops_by_doc, etags_by_doc),
        }
    }

    /// Records a successful `200 OK` or `304 Not Modified` response for `doc_id`.
    pub fn record_success(
        &mut self,
        doc_id: &str,
        now_utc_s: i64,
        not_modified: bool,
        applied_ops: usize,
        compacted: bool,
    ) {
        let st = self.ensure_doc(doc_id);
        st.last_synced_utc_s = Some(now_utc_s);
        st.backoff_until_utc_s = None;
        st.consecutive_errors = 0;
        st.auth_paused = false;
        if !not_modified {
            st.dirty_since_utc_s = None;
            st.ops_since_compaction = if compacted {
                0
            } else {
                st.ops_since_compaction.saturating_add(applied_ops)
            };
            st.last_status = "synced";
        } else {
            st.last_status = "not_modified";
        }
    }

    /// Records a transport (`http_status == 0`) or HTTP error without dropping local pending ops.
    pub fn record_http_error(
        &mut self,
        doc_id: &str,
        http_status: u16,
        retry_after_s: Option<u64>,
        now_utc_s: i64,
    ) {
        let st = self.ensure_doc(doc_id);
        st.consecutive_errors = st.consecutive_errors.saturating_add(1);
        match http_status {
            401 | 403 => {
                st.auth_paused = true;
                st.last_status = "auth_paused";
            }
            429 => {
                let wait = retry_after_s.unwrap_or(30).max(5);
                st.backoff_until_utc_s =
                    Some(now_utc_s.saturating_add(i64::try_from(wait).unwrap_or(30)));
                st.last_status = "rate_limited";
            }
            0 | 500..=599 => {
                let shift = st.consecutive_errors.saturating_sub(1).min(4);
                let exp_wait = 15_u64.saturating_mul(1_u64 << shift).min(300);
                let wait = retry_after_s.map_or(exp_wait, |r| r.clamp(5, 600));
                st.backoff_until_utc_s =
                    Some(now_utc_s.saturating_add(i64::try_from(wait).unwrap_or(300)));
                st.last_status = "backoff";
            }
            _ => {
                st.backoff_until_utc_s = Some(now_utc_s.saturating_add(300));
                st.last_status = "client_error";
            }
        }
    }

    /// Snapshot summary of key state and per-document sync status.
    #[must_use]
    pub fn status_summary(&self) -> DocSyncStatusSummary {
        let remote_key_id = match &self.key_state {
            DocSyncKeyState::NeedsKeyImport { remote_key_id } => remote_key_id.clone(),
            _ => None,
        };
        let auth_paused_docs = self.states.values().filter(|s| s.auth_paused).count();
        let dirty_docs = self
            .states
            .values()
            .filter(|s| s.dirty_since_utc_s.is_some())
            .count();
        DocSyncStatusSummary {
            key_state: self.key_state.clone(),
            remote_key_id,
            doc_count: self.docs.len(),
            auth_paused_docs,
            dirty_docs,
        }
    }

    fn plan_probes(&self, now_utc_s: i64) -> Vec<DocSyncAction> {
        let mut actions = Vec::new();
        for doc_id in &self.docs {
            if self.probed_empty.contains(doc_id) {
                continue;
            }
            let st = self.states.get(doc_id);
            if st.is_some_and(|s| is_blocked(s, now_utc_s)) {
                continue;
            }
            actions.push(DocSyncAction {
                doc_id: doc_id.clone(),
                mode: DocSyncActionMode::BootstrapProbe,
                if_none_match: None,
                include_compact_snapshot: false,
            });
        }
        actions
    }

    fn plan_sync(
        &self,
        now_utc_s: i64,
        pending_ops_by_doc: &BTreeMap<String, usize>,
        etags_by_doc: &BTreeMap<String, Option<String>>,
    ) -> Vec<DocSyncAction> {
        let mut actions = Vec::new();
        for doc_id in &self.docs {
            let Some(st) = self.states.get(doc_id) else {
                continue;
            };
            if is_blocked(st, now_utc_s) {
                continue;
            }
            let pending = pending_ops_by_doc.get(doc_id).copied().unwrap_or(0);
            let needs_push = st.dirty_since_utc_s.is_some() || pending > 0;
            if needs_push {
                let debounced = st
                    .dirty_since_utc_s
                    .is_none_or(|since| now_utc_s.saturating_sub(since) >= DOC_SYNC_DEBOUNCE_SECS);
                if debounced {
                    let include_compact = st.ops_since_compaction >= DOC_SYNC_COMPACT_OP_THRESHOLD;
                    actions.push(DocSyncAction {
                        doc_id: doc_id.clone(),
                        mode: DocSyncActionMode::Sync,
                        if_none_match: None,
                        include_compact_snapshot: include_compact,
                    });
                }
                continue;
            }
            let pull_due = st
                .last_synced_utc_s
                .is_none_or(|last| now_utc_s.saturating_sub(last) >= DOC_SYNC_PULL_INTERVAL_SECS);
            if pull_due {
                let etag = etags_by_doc.get(doc_id).and_then(Clone::clone);
                actions.push(DocSyncAction {
                    doc_id: doc_id.clone(),
                    mode: DocSyncActionMode::Sync,
                    if_none_match: etag,
                    include_compact_snapshot: false,
                });
            }
        }
        actions
    }

    fn ensure_doc(&mut self, doc_id: &str) -> &mut DocState {
        if !self.docs.iter().any(|d| d == doc_id) {
            self.docs.push(doc_id.to_owned());
        }
        self.states.entry(doc_id.to_owned()).or_default()
    }
}

fn is_blocked(state: &DocState, now_utc_s: i64) -> bool {
    if state.auth_paused {
        return true;
    }
    state
        .backoff_until_utc_s
        .is_some_and(|until| now_utc_s < until)
}
