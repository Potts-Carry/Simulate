//! Unified cross-platform ACID persistence, E2EE (`XChaCha20-Poly1305`), and `DocSyncPlanner`.

mod backend;
mod cache_store;
#[cfg(feature = "crdt-loro")]
pub mod crdt;
pub mod e2ee;
mod error;
mod schema;
pub mod sync_planner;
pub mod sync_wire;
mod user_store;

pub use cache_store::CacheStore;
#[cfg(feature = "crdt-loro")]
pub use crdt::{
    DOC_MISSIONS, NS_ATC_FILING, ServerSyncOp, SyncCursor, SyncDocKind, SyncOpEnvelope,
    SyncPullResponse, SyncPushRequest, operation_doc_id,
};
pub use e2ee::{
    E2EE_VERSION, E2eeKeyMaterial, EnvelopeKind, GROUP_KEY_WRAP_VERSION, GroupKeyWrap, HEADER_LEN,
    KEY_ID_LEN, MIN_ENVELOPE_LEN, NONCE_LEN, OperationKeyEnvelope, PRF_KDF_VERSION, PRF_SALT_LEN,
    PRF_SECRET_LEN, SMK_LEN, TAG_LEN, WRAPPED_GROUP_KEY_LEN, WRAPPED_SMK_LEN, WrappedSmk,
};
pub use error::StoreError;
pub use schema::{
    CACHE_SCHEMA_VERSION, CacheWriteBatch, LoroPendingOp, TABLE_BRIEFING_META, TABLE_GRAPHIC_TFR,
    TABLE_LOCAL_ONLY_STATE, TABLE_LORO_PENDING_OPS, TABLE_LORO_SNAPSHOTS, TABLE_LORO_SYNC_CURSOR,
    TABLE_META, TABLE_NOTAM_CONTRIB, TABLE_NOTAM_TOMBSTONES, TABLE_WEATHER_PRODUCTS,
    USER_SCHEMA_VERSION, UserWriteBatch, decode_op_key, decode_pair_key, encode_op_key,
    encode_pair_key,
};
pub use sync_planner::{
    DEFAULT_SYNC_DOCS, DOC_SYNC_COMPACT_OP_THRESHOLD, DOC_SYNC_DEBOUNCE_SECS,
    DOC_SYNC_PULL_INTERVAL_SECS, DocSyncAction, DocSyncActionMode, DocSyncKeyState, DocSyncPlanner,
    DocSyncStatusSummary, RESERVED_LOCAL_ATC_FILING_NS, RESERVED_LOCAL_CONTROL_LEASE_PREFIX,
    is_valid_sync_doc_id,
};
pub use sync_wire::{
    DocSyncWireOp, DocSyncWirePull, DocSyncWirePush, DocSyncWireServerOp, decode_base64,
    encode_base64,
};
pub use user_store::UserStore;
