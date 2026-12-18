//! Table definitions, schema versions, collision-free key codecs, and batch structs.

use std::collections::BTreeMap;

/// Schema version for `Caches/flightdeck-cache.redb`.
pub const CACHE_SCHEMA_VERSION: u32 = 1;
/// Schema version for `Application Support/flightdeck-user.redb`.
pub const USER_SCHEMA_VERSION: u32 = 1;

/// Shared metadata table name (`schema_version`, cursors, ETags, sync timestamps).
pub const TABLE_META: &str = "meta";
/// Per-source NOTAM contributions `(source_id, canonical_key) -> Notam JSON`.
pub const TABLE_NOTAM_CONTRIB: &str = "notam_contrib";
/// Active NOTAM cancellation tombstones `canonical_key -> Tombstone JSON`.
pub const TABLE_NOTAM_TOMBSTONES: &str = "notam_tombstones";
/// FAA Graphic TFR XNOTAM catalog entries `fdc_id -> entry JSON`.
pub const TABLE_GRAPHIC_TFR: &str = "graphic_tfr";
/// Retained official briefing metadata and PDF paths `briefing_id -> JSON`.
pub const TABLE_BRIEFING_META: &str = "briefing_meta";
/// Cached weather products `product_key -> JSON` (Phase 2 Airmass integration).
pub const TABLE_WEATHER_PRODUCTS: &str = "weather_products";

/// CRDT Loro snapshots `(user_id, doc_id) -> bytes`.
pub const TABLE_LORO_SNAPSHOTS: &str = "loro_snapshots";
/// Unsynced Loro ops `(user_id, doc_id, seq) -> bytes`.
pub const TABLE_LORO_PENDING_OPS: &str = "loro_pending_ops";
/// Sync cursor per Loro doc `(user_id, doc_id) -> JSON/bytes`.
pub const TABLE_LORO_SYNC_CURSOR: &str = "loro_sync_cursor";
/// Non-CRDT local/authoritative state `(namespace, key) -> bytes` (e.g. ATC filing status, pack manifests).
pub const TABLE_LOCAL_ONLY_STATE: &str = "local_only_state";

pub(crate) const CACHE_TABLES: [&str; 6] = [
    TABLE_META,
    TABLE_NOTAM_CONTRIB,
    TABLE_NOTAM_TOMBSTONES,
    TABLE_GRAPHIC_TFR,
    TABLE_BRIEFING_META,
    TABLE_WEATHER_PRODUCTS,
];

pub(crate) const USER_TABLES: [&str; 5] = [
    TABLE_META,
    TABLE_LORO_SNAPSHOTS,
    TABLE_LORO_PENDING_OPS,
    TABLE_LORO_SYNC_CURSOR,
    TABLE_LOCAL_ONLY_STATE,
];

pub(crate) const META_SCHEMA_VERSION_KEY: &[u8] = b"schema_version";

/// Encodes a two-part key `(part_a, part_b)` collision-free using a big-endian length prefix.
#[must_use]
pub fn encode_pair_key(part_a: &str, part_b: &str) -> Vec<u8> {
    let a = part_a.as_bytes();
    let b = part_b.as_bytes();
    let len_a = u32::try_from(a.len()).unwrap_or(u32::MAX);
    let mut out = Vec::with_capacity(4_usize.saturating_add(a.len()).saturating_add(b.len()));
    out.extend_from_slice(&len_a.to_be_bytes());
    out.extend_from_slice(a);
    out.extend_from_slice(b);
    out
}

/// Decodes a key produced by [`encode_pair_key`].
#[must_use]
pub fn decode_pair_key(bytes: &[u8]) -> Option<(String, String)> {
    let (len_bytes, rest) = bytes.split_at_checked(4)?;
    let arr: [u8; 4] = len_bytes.try_into().ok()?;
    let len_a = usize::try_from(u32::from_be_bytes(arr)).ok()?;
    let (a_bytes, b_bytes) = rest.split_at_checked(len_a)?;
    let part_a = std::str::from_utf8(a_bytes).ok()?.to_owned();
    let part_b = std::str::from_utf8(b_bytes).ok()?.to_owned();
    Some((part_a, part_b))
}

/// Encodes a Loro pending-op prefix `(user_id, doc_id)` for prefix range scans.
#[must_use]
pub fn encode_op_prefix(user_id: &str, doc_id: &str) -> Vec<u8> {
    let u = user_id.as_bytes();
    let d = doc_id.as_bytes();
    let len_u = u32::try_from(u.len()).unwrap_or(u32::MAX);
    let len_d = u32::try_from(d.len()).unwrap_or(u32::MAX);
    let mut out = Vec::with_capacity(8_usize.saturating_add(u.len()).saturating_add(d.len()));
    out.extend_from_slice(&len_u.to_be_bytes());
    out.extend_from_slice(u);
    out.extend_from_slice(&len_d.to_be_bytes());
    out.extend_from_slice(d);
    out
}

/// Encodes a Loro pending-op key `(user_id, doc_id, seq)` whose byte order matches ascending `seq`.
#[must_use]
pub fn encode_op_key(user_id: &str, doc_id: &str, seq: u64) -> Vec<u8> {
    let mut out = encode_op_prefix(user_id, doc_id);
    out.extend_from_slice(&seq.to_be_bytes());
    out
}

/// Decodes a key produced by [`encode_op_key`].
#[must_use]
pub fn decode_op_key(bytes: &[u8]) -> Option<(String, String, u64)> {
    let (u_len_b, rest) = bytes.split_at_checked(4)?;
    let u_len = usize::try_from(u32::from_be_bytes(u_len_b.try_into().ok()?)).ok()?;
    let (u_bytes, rest) = rest.split_at_checked(u_len)?;
    let (d_len_b, rest) = rest.split_at_checked(4)?;
    let d_len = usize::try_from(u32::from_be_bytes(d_len_b.try_into().ok()?)).ok()?;
    let (d_bytes, seq_bytes) = rest.split_at_checked(d_len)?;
    if seq_bytes.len() != 8 {
        return None;
    }
    let seq = u64::from_be_bytes(seq_bytes.try_into().ok()?);
    let user_id = std::str::from_utf8(u_bytes).ok()?.to_owned();
    let doc_id = std::str::from_utf8(d_bytes).ok()?.to_owned();
    Some((user_id, doc_id, seq))
}

/// One unsynced Loro operation entry stored in `loro_pending_ops`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoroPendingOp {
    /// Monotonic local sequence number.
    pub seq: u64,
    /// Opaque Loro update bytes.
    pub payload: Vec<u8>,
}

/// Single-table mutation batch used internally by [`CacheWriteBatch`] and [`UserWriteBatch`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableMutation {
    /// Whether to clear the entire table before applying upserts.
    pub clear: bool,
    /// Key-value pairs to insert or replace.
    pub upserts: BTreeMap<Vec<u8>, Vec<u8>>,
    /// Keys to delete.
    pub deletes: Vec<Vec<u8>>,
}

impl TableMutation {
    /// Stages an upsert into this table mutation.
    pub fn put(&mut self, key: Vec<u8>, val: Vec<u8>) {
        self.upserts.insert(key, val);
    }

    /// Stages a key deletion into this table mutation.
    pub fn delete(&mut self, key: Vec<u8>) {
        self.upserts.remove(&key);
        self.deletes.push(key);
    }
}

/// Atomic batch of writes committed in one transaction to [`crate::CacheStore`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CacheWriteBatch {
    /// Mutations to `meta`.
    pub meta: TableMutation,
    /// Mutations to `notam_contrib`.
    pub notam_contrib: TableMutation,
    /// Mutations to `notam_tombstones`.
    pub notam_tombstones: TableMutation,
    /// Mutations to `graphic_tfr`.
    pub graphic_tfr: TableMutation,
    /// Mutations to `briefing_meta`.
    pub briefing_meta: TableMutation,
    /// Mutations to `weather_products`.
    pub weather_products: TableMutation,
}

/// Atomic batch of writes committed in one transaction to [`crate::UserStore`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserWriteBatch {
    /// Mutations to `meta`.
    pub meta: TableMutation,
    /// Mutations to `loro_snapshots`.
    pub loro_snapshots: TableMutation,
    /// Mutations to `loro_pending_ops`.
    pub loro_pending_ops: TableMutation,
    /// Mutations to `loro_sync_cursor`.
    pub loro_sync_cursor: TableMutation,
    /// Mutations to `local_only_state`.
    pub local_only_state: TableMutation,
}
