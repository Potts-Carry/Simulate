//! Ephemeral EFB situational-awareness cache (`Caches/flightdeck-cache.redb`).

use crate::backend::{KvBackend, TableCommit};
use crate::error::StoreError;
use crate::schema::{
    CACHE_SCHEMA_VERSION, CACHE_TABLES, CacheWriteBatch, META_SCHEMA_VERSION_KEY,
    TABLE_BRIEFING_META, TABLE_GRAPHIC_TFR, TABLE_META, TABLE_NOTAM_CONTRIB,
    TABLE_NOTAM_TOMBSTONES, TABLE_WEATHER_PRODUCTS, TableMutation, decode_pair_key,
    encode_pair_key,
};

/// ACID cache store for NOTAMs, Graphic TFRs, briefing archives, and weather products.
///
/// Stored in `Caches/` so OS eviction or schema upgrades safely trigger a clean rebuild.
pub struct CacheStore {
    backend: KvBackend,
}

impl CacheStore {
    /// Opens or creates a native `redb` cache at `path`, rebuilding cleanly on schema mismatch
    /// or corrupt cache files.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] if the file cannot be created or initialized even after recreation.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self, StoreError> {
        let path = path.as_ref();
        let backend = match KvBackend::open_redb(path, &CACHE_TABLES) {
            Ok(db) => db,
            Err(_) => {
                if path.exists() {
                    std::fs::remove_file(path).ok();
                }
                KvBackend::open_redb(path, &CACHE_TABLES)?
            }
        };
        let store = Self { backend };
        store.ensure_schema()?;
        Ok(store)
    }

    /// Creates an in-memory cache store (used on `wasm32` and in offline tests).
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] if initialization fails.
    pub fn in_memory() -> Result<Self, StoreError> {
        let store = Self {
            backend: KvBackend::in_memory(&CACHE_TABLES)?,
        };
        store.ensure_schema()?;
        Ok(store)
    }

    fn ensure_schema(&self) -> Result<(), StoreError> {
        let current = self
            .backend
            .get(TABLE_META, META_SCHEMA_VERSION_KEY)?
            .and_then(|bytes| {
                let arr: [u8; 4] = bytes.as_slice().try_into().ok()?;
                Some(u32::from_be_bytes(arr))
            });
        if current == Some(CACHE_SCHEMA_VERSION) {
            return Ok(());
        }
        self.clear_all()
    }

    /// Clears all cache tables and writes the current [`CACHE_SCHEMA_VERSION`].
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] if the atomic reset fails.
    pub fn clear_all(&self) -> Result<(), StoreError> {
        let mut batch = CacheWriteBatch::default();
        batch.meta.clear = true;
        batch.notam_contrib.clear = true;
        batch.notam_tombstones.clear = true;
        batch.graphic_tfr.clear = true;
        batch.briefing_meta.clear = true;
        batch.weather_products.clear = true;
        batch.meta.put(
            META_SCHEMA_VERSION_KEY.to_vec(),
            CACHE_SCHEMA_VERSION.to_be_bytes().to_vec(),
        );
        self.apply_batch(&batch)
    }

    /// Commits all staged cache mutations in a single ACID transaction.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] if the transaction fails to commit.
    pub fn apply_batch(&self, batch: &CacheWriteBatch) -> Result<(), StoreError> {
        let ops = [
            TableCommit {
                table: TABLE_META,
                mutation: &batch.meta,
            },
            TableCommit {
                table: TABLE_NOTAM_CONTRIB,
                mutation: &batch.notam_contrib,
            },
            TableCommit {
                table: TABLE_NOTAM_TOMBSTONES,
                mutation: &batch.notam_tombstones,
            },
            TableCommit {
                table: TABLE_GRAPHIC_TFR,
                mutation: &batch.graphic_tfr,
            },
            TableCommit {
                table: TABLE_BRIEFING_META,
                mutation: &batch.briefing_meta,
            },
            TableCommit {
                table: TABLE_WEATHER_PRODUCTS,
                mutation: &batch.weather_products,
            },
        ];
        self.backend.commit(&ops)
    }

    /// Reads one metadata entry by key.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn get_meta(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.backend.get(TABLE_META, key.as_bytes())
    }

    /// Sets one metadata entry by key in a single transaction.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on commit failure.
    pub fn put_meta(&self, key: &str, value: Vec<u8>) -> Result<(), StoreError> {
        let mut batch = CacheWriteBatch::default();
        batch.meta.put(key.as_bytes().to_vec(), value);
        self.apply_batch(&batch)
    }

    /// Lists all persisted `(source_id, canonical_key, payload)` NOTAM contributions.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn list_notam_contributions(&self) -> Result<Vec<(String, String, Vec<u8>)>, StoreError> {
        let rows = self.backend.list_all(TABLE_NOTAM_CONTRIB)?;
        Ok(rows
            .into_iter()
            .filter_map(|(k, v)| decode_pair_key(&k).map(|(src, key)| (src, key, v)))
            .collect())
    }

    /// Lists all persisted `(canonical_key, payload)` NOTAM tombstones.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn list_notam_tombstones(&self) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
        decode_utf8_rows(self.backend.list_all(TABLE_NOTAM_TOMBSTONES)?)
    }

    /// Lists all persisted `(fdc_id, payload)` Graphic TFR catalog entries.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn list_graphic_tfrs(&self) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
        decode_utf8_rows(self.backend.list_all(TABLE_GRAPHIC_TFR)?)
    }

    /// Lists all persisted `(briefing_id, payload)` briefing archive records.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn list_briefing_meta(&self) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
        decode_utf8_rows(self.backend.list_all(TABLE_BRIEFING_META)?)
    }

    /// Lists all persisted `(product_key, payload)` weather products.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on backend read failure.
    pub fn list_weather_products(&self) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
        decode_utf8_rows(self.backend.list_all(TABLE_WEATHER_PRODUCTS)?)
    }

    /// Stages a NOTAM contribution upsert into `batch` using collision-free composite keys.
    pub fn stage_notam_upsert(
        batch: &mut CacheWriteBatch,
        source_id: &str,
        canonical_key: &str,
        payload: Vec<u8>,
    ) {
        batch
            .notam_contrib
            .put(encode_pair_key(source_id, canonical_key), payload);
    }

    /// Stages a NOTAM contribution deletion into `batch`.
    pub fn stage_notam_delete(batch: &mut CacheWriteBatch, source_id: &str, canonical_key: &str) {
        batch
            .notam_contrib
            .delete(encode_pair_key(source_id, canonical_key));
    }

    /// Exports all cache tables into a portable snapshot byte buffer (for WASM OPFS/IndexedDB).
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on read or encoding failure.
    pub fn export_bytes(&self) -> Result<Vec<u8>, StoreError> {
        self.backend.export_snapshot_bytes(&CACHE_TABLES)
    }

    /// Imports a snapshot byte buffer into the cache, clearing if the schema version differs.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] if `bytes` is malformed.
    pub fn import_bytes(&self, bytes: &[u8]) -> Result<(), StoreError> {
        self.backend.import_snapshot_bytes(&CACHE_TABLES, bytes)?;
        self.ensure_schema()
    }
}

fn decode_utf8_rows(rows: Vec<(Vec<u8>, Vec<u8>)>) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
    let mut out = Vec::with_capacity(rows.len());
    for (k, v) in rows {
        if let Ok(key) = String::from_utf8(k) {
            out.push((key, v));
        }
    }
    Ok(out)
}

#[allow(dead_code)]
fn _touch(_: TableMutation) {}
