//! Refresh national FAA graphics using wall-clock UTC, independent of simulation rate.

use flightdeck_map::airspace::tfr::{TfrCatalog, TfrOverlay};
use sim_maplibre::{EfbMapSurface, MapAdapterError};
use std::sync::{Arc, mpsc};
use web_time::{SystemTime, UNIX_EPOCH};

#[cfg(target_arch = "wasm32")]
mod browser;

const REFRESH: i64 = 300;
const MAX_AGE: i64 = 86_400;

pub(super) struct GraphicFeed {
    catalog: Arc<TfrCatalog>,
    download: Option<mpsc::Receiver<TfrCatalog>>,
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
            Some(Self::new(browser::cached().unwrap_or_default()))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            None
        }
    }

    #[cfg(any(target_arch = "wasm32", test))]
    fn new(cache: TfrCatalog) -> Self {
        Self {
            catalog: Arc::new(cache),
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

    fn accept(&mut self, incoming: Option<TfrCatalog>, now: i64) {
        self.refresh_at = now.saturating_add(REFRESH);
        self.download = None;
        self.dirty = true;
        self.stale = incoming.is_none();
        if let Some(catalog) = incoming {
            self.catalog = Arc::new(catalog);
        }
    }

    fn advance(&mut self, now: i64) {
        let checked = self.catalog.checked_at();
        let age = now.saturating_sub(checked);
        // A suspended tab can resume after many refreshes or across a clock change.
        if checked != 0 && !(0..=MAX_AGE).contains(&age) {
            self.catalog = Arc::default();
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
                Ok(catalog) => self.accept(Some(catalog), now),
                Err(mpsc::TryRecvError::Disconnected) => self.accept(None, now),
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        self.advance(now);
        #[cfg(target_arch = "wasm32")]
        if self.download.is_none() && now >= self.refresh_at {
            self.download = Some(browser::request(self.catalog.clone(), now));
        }
        if !self.dirty {
            return Ok(false);
        }
        let overlay = surface.set_graphic_tfrs(self.catalog.clone(), now, self.stale)?;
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
