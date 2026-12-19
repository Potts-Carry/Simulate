//! Coastal elevation correction for the imagery drape. Reuse the active
//! OpenMapTiles source, disk cache and the z13 parent when overzoomed.

use std::sync::{Arc, OnceLock};

use maplibre::io::{source_client::HttpClient, tile_json::TileJson};
use sim_scenery::{TerrariumTile, TileId};

use super::{HybridTileLoader, fetch_negative_cached};
use crate::{
    runtime::tile_json::cached_tile_json_bytes,
    water::{OceanDrape, ocean_mask},
};

#[derive(Clone)]
pub(super) struct Surface {
    source: String,
    template: Arc<OnceLock<String>>,
}

impl Surface {
    pub(super) fn remember(&self, url: &str, bytes: &[u8]) {
        if url == self.source
            && self.template.get().is_none()
            && let Ok(json) = TileJson::from_json_slice(bytes)
            && let Some(template) = json.tiles.into_iter().next()
        {
            let _already_set = self.template.set(template);
        }
    }
}

impl HybridTileLoader {
    /// Use the real-world water source for the surface drape. Reuse its
    /// resolved TileJSON. A missing service leaves the DEM fallback available.
    #[must_use]
    pub fn with_ocean_drape(mut self, source: Option<String>) -> Self {
        self.ocean = source.map(|source| {
            let surface = Surface {
                source,
                template: Arc::default(),
            };
            if let Some(bytes) = cached_tile_json_bytes(&surface.source) {
                surface.remember(&surface.source, &bytes);
            }
            surface
        });
        self
    }

    pub(super) async fn ocean_pixels(
        &self,
        tile: TileId,
        dem: &TerrariumTile,
    ) -> Option<OceanDrape> {
        let template = self.ocean.as_ref()?.template.get()?;
        if !coastal(tile.zoom, dem) {
            return None;
        }
        let zoom = tile.zoom.min(13);
        let delta = tile.zoom - zoom;
        let url = template
            .replace("{z}", &zoom.to_string())
            .replace("{x}", &(tile.x >> delta).to_string())
            .replace("{y}", &(tile.y >> delta).to_string());
        let fetch = fetch_negative_cached(&self.missing, &url, || self.platform.fetch(&url));
        #[cfg(not(target_arch = "wasm32"))]
        let bytes = tokio::time::timeout(std::time::Duration::from_millis(1200), fetch)
            .await
            .ok()?
            .ok()?;
        #[cfg(target_arch = "wasm32")]
        let bytes = wasm_timeout(1200, fetch).await?.ok()?;
        ocean_mask(&bytes, tile, zoom, dem.width() as usize)
    }
}

#[cfg(target_arch = "wasm32")]
struct WasmTimerState {
    fired: bool,
    waker: Option<std::task::Waker>,
}

#[cfg(target_arch = "wasm32")]
struct WasmTimeout<F> {
    fut: std::pin::Pin<Box<F>>,
    state: std::rc::Rc<std::cell::RefCell<WasmTimerState>>,
    handle: Option<i32>,
    _callback: Option<wasm_bindgen::closure::Closure<dyn FnMut()>>,
}

#[cfg(target_arch = "wasm32")]
impl<F> Drop for WasmTimeout<F> {
    fn drop(&mut self) {
        if let (Some(handle), Some(win)) = (self.handle.take(), web_sys::window()) {
            win.clear_timeout_with_handle(handle);
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl<F: std::future::Future> std::future::Future for WasmTimeout<F> {
    type Output = Option<F::Output>;

    fn poll(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let this = self.get_mut();
        if let std::task::Poll::Ready(out) = this.fut.as_mut().poll(cx) {
            return std::task::Poll::Ready(Some(out));
        }
        if let Ok(mut state) = this.state.try_borrow_mut() {
            if state.fired {
                return std::task::Poll::Ready(None);
            }
            state.waker = Some(cx.waker().clone());
        }
        std::task::Poll::Pending
    }
}

#[cfg(target_arch = "wasm32")]
async fn wasm_timeout<F: std::future::Future>(ms: i32, fut: F) -> Option<F::Output> {
    use std::{cell::RefCell, rc::Rc};
    use wasm_bindgen::{JsCast, closure::Closure};

    let state = Rc::new(RefCell::new(WasmTimerState {
        fired: false,
        waker: None,
    }));
    let (handle, callback) = if let Some(win) = web_sys::window() {
        let cb_state = Rc::clone(&state);
        let cb = Closure::once(move || {
            if let Ok(mut st) = cb_state.try_borrow_mut() {
                st.fired = true;
                if let Some(waker) = st.waker.take() {
                    waker.wake();
                }
            }
        });
        let id = win
            .set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), ms)
            .ok();
        (id, Some(cb))
    } else {
        (None, None)
    };
    WasmTimeout {
        fut: Box::pin(fut),
        state,
        handle,
        _callback: callback,
    }
    .await
}

// Skip high ground, coarse ancestors, and entirely deep-ocean tiles.
fn coastal(zoom: u8, tile: &TerrariumTile) -> bool {
    if !(10..=15).contains(&zoom) || tile.width() != tile.height() || tile.width() != 256 {
        return false;
    }
    let mut low = false;
    let mut shelf = false;
    for y in 0..tile.height() {
        for x in 0..tile.width() {
            if let Some(h) = tile.texel(x, y) {
                // Land-only children can share a beach with their wet
                // sibling even when the land survey ends several metres high.
                low |= h < if zoom >= 13 { 45.0 } else { 2.0 };
                shelf |= h > -500.0;
                if low && shelf {
                    return true;
                }
            }
        }
    }
    false
}
