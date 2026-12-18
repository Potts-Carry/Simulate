//! Persistence serialization and incremental `CacheStore` load/flush helpers for [`super::NotamCoordinator`].

use super::{NotamCoordinator, StoredContribution};
use crate::env_gate;
use crate::error::NotamError;
use crate::model::{BriefingArchiveEntry, ClientTombstone};
use crate::planner::ScopeSyncState;
use crate::source::SourceHealth;
use flightdeck_map::airspace::tfr::TfrCatalog;
use flightdeck_store::{CacheStore, CacheWriteBatch};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const META_HEALTH_KEY: &str = "notam_source_health";
const META_PLANNER_SCOPES_KEY: &str = "notam_planner_scopes";
const META_TFR_CHECKED_AT_KEY: &str = "graphic_tfr_checked_at";

#[derive(Serialize, Deserialize)]
struct HealthSnapshot {
    sources: BTreeMap<String, SourceHealth>,
}

#[derive(Serialize, Deserialize)]
struct PlannerScopesSnapshot {
    scopes: BTreeMap<String, ScopeSyncState>,
}

impl NotamCoordinator {
    /// Restores coordinator state from [`CacheStore`] (`Caches/flightdeck-cache.redb` or WASM snapshot)
    /// and prunes expired/stale entries at `now_utc_s`.
    ///
    /// # Errors
    ///
    /// Returns [`NotamError::Store`] if reading from `store` fails.
    pub fn load_from_cache(store: &CacheStore, now_utc_s: i64) -> Result<Self, NotamError> {
        let mut coord = Self::new();

        if let Some(bytes) = store.get_meta(META_HEALTH_KEY)?
            && let Ok(snap) = serde_json::from_slice::<HealthSnapshot>(&bytes)
        {
            coord.health = snap.sources;
        }

        if let Some(bytes) = store.get_meta(META_PLANNER_SCOPES_KEY)?
            && let Ok(snap) = serde_json::from_slice::<PlannerScopesSnapshot>(&bytes)
        {
            coord.planner.restore_scopes(snap.scopes);
        }

        let tfr_checked_at = store
            .get_meta(META_TFR_CHECKED_AT_KEY)?
            .and_then(|b| std::str::from_utf8(&b).ok()?.parse::<i64>().ok())
            .unwrap_or(0);
        let tfr_entries: Vec<Vec<u8>> = store
            .list_graphic_tfrs()?
            .into_iter()
            .map(|(_, bytes)| bytes)
            .collect();
        if !tfr_entries.is_empty() {
            coord.tfr_catalog = TfrCatalog::from_cached_entries(tfr_checked_at, &tfr_entries);
        }

        for (src, wire_key, bytes) in store.list_notam_contributions()? {
            if let Ok(mut entry) = serde_json::from_slice::<StoredContribution>(&bytes) {
                if !coord.allow_test_notams
                    && env_gate::is_test_or_regression_notam(
                        &entry.item.notam_id,
                        &entry.item.text,
                        &entry.item.raw_text,
                    )
                {
                    continue;
                }
                Self::refine_item_geometry(&mut entry.item);
                coord.contributions.insert((src, wire_key), entry);
            }
        }

        for (wire_key, bytes) in store.list_notam_tombstones()? {
            if let Ok(tomb) = serde_json::from_slice::<ClientTombstone>(&bytes) {
                coord.tombstones.insert(wire_key, tomb);
            }
        }

        for (_, bytes) in store.list_briefing_meta()? {
            if let Ok(entry) = serde_json::from_slice::<BriefingArchiveEntry>(&bytes) {
                coord.briefings.push(entry);
            }
        }
        coord
            .briefings
            .sort_by_key(|b| (b.fetched_utc_s, b.briefing_id.clone()));

        coord.prune(now_utc_s);
        coord.pending_batch = CacheWriteBatch::default();
        Ok(coord)
    }

    /// Atomically flushes staged incremental mutations to [`CacheStore`] in one ACID transaction.
    ///
    /// # Errors
    ///
    /// Returns [`NotamError::Store`] if committing the write batch fails.
    pub fn flush_to_cache(&mut self, store: &CacheStore) -> Result<(), NotamError> {
        let mut batch = std::mem::take(&mut self.pending_batch);
        self.stage_meta(&mut batch)?;
        self.stage_graphic_tfrs(&mut batch);
        store.apply_batch(&batch)?;
        self.meta_dirty = false;
        self.tfr_dirty = false;
        Ok(())
    }

    pub(super) fn stage_contribution_upsert(&mut self, src: &str, wire_key: &str) {
        if let Some(entry) = self
            .contributions
            .get(&(src.to_owned(), wire_key.to_owned()))
            && let Ok(bytes) = serde_json::to_vec(entry)
        {
            CacheStore::stage_notam_upsert(&mut self.pending_batch, src, wire_key, bytes);
        }
    }

    pub(super) fn stage_contribution_delete(&mut self, src: &str, wire_key: &str) {
        CacheStore::stage_notam_delete(&mut self.pending_batch, src, wire_key);
    }

    pub(super) fn stage_tombstone_upsert(&mut self, tomb: &ClientTombstone) {
        if let Ok(bytes) = serde_json::to_vec(tomb) {
            self.pending_batch
                .notam_tombstones
                .put(tomb.canonical_key.as_bytes().to_vec(), bytes);
        }
    }

    pub(super) fn stage_tombstone_delete(&mut self, wire_key: &str) {
        self.pending_batch
            .notam_tombstones
            .delete(wire_key.as_bytes().to_vec());
    }

    pub(super) fn stage_briefing_upsert(&mut self, entry: &BriefingArchiveEntry) {
        if let Ok(bytes) = serde_json::to_vec(entry) {
            self.pending_batch
                .briefing_meta
                .put(entry.briefing_id.as_bytes().to_vec(), bytes);
        }
    }

    pub(super) fn stage_briefing_delete(&mut self, briefing_id: &str) {
        self.pending_batch
            .briefing_meta
            .delete(briefing_id.as_bytes().to_vec());
    }

    fn stage_meta(&self, batch: &mut CacheWriteBatch) -> Result<(), NotamError> {
        if !self.meta_dirty && !self.tfr_dirty {
            return Ok(());
        }
        let health_bytes = serde_json::to_vec(&HealthSnapshot {
            sources: self.health.clone(),
        })?;
        batch
            .meta
            .put(META_HEALTH_KEY.as_bytes().to_vec(), health_bytes);

        let scopes_bytes = serde_json::to_vec(&PlannerScopesSnapshot {
            scopes: self.planner.scopes().clone(),
        })?;
        batch
            .meta
            .put(META_PLANNER_SCOPES_KEY.as_bytes().to_vec(), scopes_bytes);

        batch.meta.put(
            META_TFR_CHECKED_AT_KEY.as_bytes().to_vec(),
            self.tfr_catalog.checked_at().to_string().into_bytes(),
        );
        Ok(())
    }

    fn stage_graphic_tfrs(&self, batch: &mut CacheWriteBatch) {
        if !self.tfr_dirty {
            return;
        }
        batch.graphic_tfr.clear = true;
        for (fdc_id, bytes) in self.tfr_catalog.export_entries() {
            batch.graphic_tfr.put(fdc_id.into_bytes(), bytes);
        }
    }
}
