//! Refresh national FAA graphics and unified NOTAMs using wall-clock UTC, independent of simulation rate.

use flightdeck_map::airspace::tfr::TfrOverlay;
use flightdeck_notam::NotamCoordinator;
use flightdeck_store::CacheStore;
use sim_maplibre::{EfbMapSurface, MapAdapterError};
use std::collections::BTreeMap;
use std::sync::{Arc, mpsc};
use web_time::{SystemTime, UNIX_EPOCH};

#[cfg(target_arch = "wasm32")]
mod browser;

const REFRESH: i64 = 300;
const MAX_AGE: i64 = 86_400;

/// Downloaded Graphic TFR payload (raw index + XML details) applied inside [`NotamCoordinator`].
pub(super) struct DownloadedGraphicBatch {
    pub(super) index_json: String,
    pub(super) details: BTreeMap<String, String>,
    pub(super) now_utc_s: i64,
}

pub(super) struct GraphicFeed {
    coordinator: NotamCoordinator,
    cache_store: Option<CacheStore>,
    download: Option<mpsc::Receiver<DownloadedGraphicBatch>>,
    refresh_at: i64,
    change_at: Option<i64>,
    previous: i64,
    stale: bool,
    hidden: bool,
    dirty: bool,
    coverage: String,
}

impl GraphicFeed {
    pub(super) fn for_host() -> Option<Self> {
        #[cfg(target_arch = "wasm32")]
        {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs().cast_signed());
            let (coordinator, cache_store) = browser::load_restored(now);
            Some(Self::with_coordinator(coordinator, cache_store))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            None
        }
    }

    #[cfg(any(target_arch = "wasm32", test))]
    fn with_coordinator(coordinator: NotamCoordinator, cache_store: Option<CacheStore>) -> Self {
        Self {
            coordinator,
            cache_store,
            download: None,
            refresh_at: 0,
            change_at: None,
            previous: 0,
            stale: true,
            hidden: false,
            dirty: true,
            coverage: "TFR WAIT".to_owned(),
        }
    }

    pub(super) fn status(&self) -> (String, bool) {
        if self.hidden {
            ("TFR OFF".to_owned(), false)
        } else {
            (self.coverage.clone(), true)
        }
    }

    pub(super) fn toggle(&mut self) {
        self.hidden = !self.hidden;
        self.dirty = true;
        self.download = None;
        self.stale = true;
        self.refresh_at = 0;
    }

    fn accept(&mut self, incoming: Option<DownloadedGraphicBatch>, now: i64) {
        self.refresh_at = now.saturating_add(REFRESH);
        self.download = None;
        self.dirty = true;
        let Some(batch) = incoming else {
            self.coordinator
                .ingest_graphic_tfr_error(0, None, "unavailable", now);
            self.stale = true;
            return;
        };
        if self
            .coordinator
            .ingest_graphic_tfr_index(&batch.index_json, batch.now_utc_s)
            .is_err()
        {
            self.coordinator
                .ingest_graphic_tfr_error(0, None, "invalid_index", now);
            self.stale = true;
            return;
        }
        let _ = self
            .coordinator
            .ingest_graphic_tfr_details(&batch.details, batch.now_utc_s);
        if let Some(store) = &self.cache_store
            && self.coordinator.flush_to_cache(store).is_ok()
        {
            #[cfg(target_arch = "wasm32")]
            if let Ok(bytes) = store.export_bytes() {
                browser::persist_snapshot(&bytes);
            }
        }
        self.stale = false;
    }

    fn advance(&mut self, now: i64) {
        let checked = self.coordinator.tfr_catalog().checked_at();
        let age = now.saturating_sub(checked);
        // A suspended tab can resume after many refreshes or across a clock change.
        if checked != 0 && !(0..=MAX_AGE).contains(&age) {
            self.coordinator.advance_time(now);
            if now < checked {
                self.coordinator = NotamCoordinator::new();
            }
            self.stale = true;
            self.dirty = true;
            self.refresh_at = 0;
        }
        if !self.stale && age > REFRESH + 30 {
            self.stale = true;
            self.dirty = true;
        }
        if now < self.previous {
            self.refresh_at = 0;
            self.dirty = true;
        }
        self.previous = now;
        self.dirty |= self.change_at.is_some_and(|boundary| now >= boundary);
    }

    pub(super) fn poll(&mut self, surface: &mut EfbMapSurface) -> Result<bool, MapAdapterError> {
        let Ok(elapsed) = SystemTime::now().duration_since(UNIX_EPOCH) else {
            return Ok(false);
        };
        let now = elapsed.as_secs().cast_signed();
        if self.hidden {
            if !self.dirty {
                return Ok(false);
            }
            surface.set_graphic_tfrs(Arc::default(), now, true)?;
            self.dirty = false;
            return Ok(true);
        }
        if let Some(rx) = &self.download {
            match rx.try_recv() {
                Ok(batch) => self.accept(Some(batch), now),
                Err(mpsc::TryRecvError::Disconnected) => self.accept(None, now),
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        self.advance(now);
        #[cfg(target_arch = "wasm32")]
        if self.download.is_none() && now >= self.refresh_at {
            let pending = self.coordinator.pending_tfr_details();
            let catalog_ref = Arc::new(self.coordinator.tfr_catalog().clone());
            let _ = pending;
            self.download = Some(browser::request(catalog_ref, now));
        }
        if !self.dirty {
            return Ok(false);
        }
        let catalog = Arc::new(self.coordinator.tfr_catalog().clone());
        let overlay = surface.set_graphic_tfrs(catalog, now, self.stale)?;
        self.publish(&overlay);
        Ok(true)
    }

    fn publish(&mut self, overlay: &TfrOverlay) {
        self.dirty = false;
        self.change_at = overlay.next_change;
        self.coverage = if overlay.checked_at == 0 {
            if self.download.is_some() {
                "TFR WAIT"
            } else {
                "TFR N/A"
            }
            .to_owned()
        } else if self.stale {
            "TFR STALE".to_owned()
        } else {
            format!("TFR {}/{}", overlay.mapped_ids.len(), overlay.listed)
        };
    }
}

#[cfg(test)]
mod tests;
