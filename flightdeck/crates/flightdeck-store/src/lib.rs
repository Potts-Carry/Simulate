//! Unified cross-platform ACID persistence for FlightDeck EFB caches and user state.

mod backend;
mod cache_store;
#[cfg(all(feature = "crdt-loro", not(target_arch = "wasm32")))]
pub mod crdt;
mod error;
mod schema;
mod user_store;

pub use cache_store::CacheStore;
#[cfg(all(feature = "crdt-loro", not(target_arch = "wasm32")))]
pub use crdt::{
    ServerSyncOp, SyncCursor, SyncDocKind, SyncOpEnvelope, SyncPullResponse, SyncPushRequest,
};
pub use error::StoreError;
pub use schema::{
    CACHE_SCHEMA_VERSION, CacheWriteBatch, LoroPendingOp, TABLE_BRIEFING_META, TABLE_GRAPHIC_TFR,
    TABLE_LOCAL_ONLY_STATE, TABLE_LORO_PENDING_OPS, TABLE_LORO_SNAPSHOTS, TABLE_LORO_SYNC_CURSOR,
    TABLE_META, TABLE_NOTAM_CONTRIB, TABLE_NOTAM_TOMBSTONES, TABLE_WEATHER_PRODUCTS,
    USER_SCHEMA_VERSION, UserWriteBatch, decode_op_key, decode_pair_key, encode_op_key,
    encode_pair_key,
};
pub use user_store::UserStore;
