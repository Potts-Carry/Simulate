//! Asynchronous browser fetcher and Cache API backing for `dist/hangar/*.simpack` archives.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use js_sys::Uint8Array;
use sim_pack::{SimpackArchive, install_runtime_pack, is_runtime_pack_installed};
use tracing::{info, warn};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Cache, Request, RequestInit, RequestMode, Response};

use crate::esc_menu::catalog::HangarModel;
use crate::vehicles::FreeFlightVehicle;

const HANGAR_CACHE_NAME: &str = "simulate-hangar-v1";

/// Download state of one lazy `.simpack` archive in the browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackFetchState {
    /// Archive download and verification are currently in flight.
    Loading,
    /// Archive is verified and installed in `sim_pack`'s runtime store.
    Ready,
    /// Download or verification failed with a user-visible message.
    Failed(String),
}

/// Manages asynchronous on-demand fetching of offloaded `.simpack` vehicle archives in WASM.
#[derive(Clone, Default)]
pub struct WebHangarLoader {
    states: Rc<RefCell<HashMap<String, PackFetchState>>>,
    just_ready: Rc<RefCell<Vec<String>>>,
    pending_launch: Option<usize>,
}

impl WebHangarLoader {
    /// Creates an empty loader with no active fetches.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Maps a [`HangarModel`] to its lazy `.simpack` id when offloaded from the WASM binary.
    #[must_use]
    pub const fn pack_for_model(model: HangarModel) -> Option<&'static str> {
        #[cfg(feature = "web-lazy-hangar")]
        {
            match model {
                HangarModel::C172p => Some("c172p"),
                HangarModel::P38g => Some("p38g"),
                HangarModel::Wp3d => Some("wp3d"),
                HangarModel::Longitude => Some("longitude"),
                HangarModel::X500 => Some("x500"),
                HangarModel::Raketa => Some("raketa"),
                HangarModel::C172
                | HangarModel::FixedWingUav
                | HangarModel::LunarLander
                | HangarModel::External(_) => None,
            }
        }
        #[cfg(not(feature = "web-lazy-hangar"))]
        {
            let _ = model;
            None
        }
    }

    /// Maps a [`FreeFlightVehicle`] to its lazy `.simpack` id when offloaded from the WASM binary.
    #[must_use]
    pub const fn pack_for_vehicle(vehicle: FreeFlightVehicle) -> Option<&'static str> {
        #[cfg(feature = "web-lazy-hangar")]
        {
            match vehicle {
                FreeFlightVehicle::JsbsimC172p => Some("c172p"),
                FreeFlightVehicle::JsbsimP38g => Some("p38g"),
                FreeFlightVehicle::JsbsimWp3d => Some("wp3d"),
                FreeFlightVehicle::JsbsimLongitude => Some("longitude"),
                FreeFlightVehicle::AviateX500Direct => Some("x500"),
                FreeFlightVehicle::JsbsimC172
                | FreeFlightVehicle::AviateFixedWingDirect
                | FreeFlightVehicle::C172Mission
                | FreeFlightVehicle::Kinematic
                | FreeFlightVehicle::External(_) => None,
            }
        }
        #[cfg(not(feature = "web-lazy-hangar"))]
        {
            let _ = vehicle;
            None
        }
    }

    /// Records a Hangar vehicle index to launch automatically once its `.simpack` finishes loading.
    pub fn set_pending_launch(&mut self, vehicle_index: usize) {
        self.pending_launch = Some(vehicle_index);
    }

    /// Takes any deferred Hangar vehicle launch index once its pack is ready.
    pub fn take_pending_launch(&mut self) -> Option<usize> {
        self.pending_launch.take()
    }

    /// Returns and clears pack ids that transitioned to [`PackFetchState::Ready`] since last poll.
    pub fn drain_ready(&self) -> Vec<String> {
        std::mem::take(&mut *self.just_ready.borrow_mut())
    }

    /// Current fetch state for `pack_id`, starting a background download if not yet requested.
    pub fn ensure_pack(&self, pack_id: &str) -> PackFetchState {
        if is_runtime_pack_installed(pack_id) {
            return PackFetchState::Ready;
        }
        if let Some(state) = self.states.borrow().get(pack_id) {
            return state.clone();
        }
        self.states
            .borrow_mut()
            .insert(pack_id.to_owned(), PackFetchState::Loading);
        let id = pack_id.to_owned();
        let states = Rc::clone(&self.states);
        let just_ready = Rc::clone(&self.just_ready);
        spawn_local(async move {
            match fetch_and_install(&id).await {
                Ok(()) => {
                    info!(pack_id = %id, "installed lazy hangar pack");
                    states
                        .borrow_mut()
                        .insert(id.clone(), PackFetchState::Ready);
                    just_ready.borrow_mut().push(id);
                }
                Err(err) => {
                    warn!(pack_id = %id, error = %err, "lazy hangar pack fetch failed");
                    states.borrow_mut().insert(id, PackFetchState::Failed(err));
                }
            }
        });
        PackFetchState::Loading
    }
}

async fn fetch_and_install(pack_id: &str) -> Result<(), String> {
    let url = format!("hangar/{pack_id}.simpack");
    let bytes = fetch_bytes_cached(&url).await?;
    let archive = SimpackArchive::from_bytes(bytes).map_err(|err| err.to_string())?;
    install_runtime_pack(pack_id, archive);
    Ok(())
}

async fn fetch_bytes_cached(url: &str) -> Result<Vec<u8>, String> {
    let window = web_sys::window().ok_or_else(|| "missing browser window".to_owned())?;
    let cache = open_hangar_cache(&window).await;
    if let Some(c) = cache.as_ref()
        && let Ok(found) = JsFuture::from(c.match_with_str(url)).await
        && let Ok(resp) = found.dyn_into::<Response>()
        && resp.ok()
    {
        return response_to_vec(&resp).await;
    }
    let init = RequestInit::new();
    init.set_method("GET");
    init.set_mode(RequestMode::SameOrigin);
    let request = Request::new_with_str_and_init(url, &init)
        .map_err(|err| format!("failed creating request for {url}: {err:?}"))?;
    let resp_val = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|err| format!("network error fetching {url}: {err:?}"))?;
    let resp: Response = resp_val
        .dyn_into()
        .map_err(|_| format!("invalid response object for {url}"))?;
    if !resp.ok() {
        return Err(format!("HTTP {} fetching {url}", resp.status()));
    }
    if let Some(c) = cache.as_ref()
        && let Ok(clone) = resp.clone()
    {
        drop(JsFuture::from(c.put_with_str(url, &clone)).await);
    }
    response_to_vec(&resp).await
}

async fn open_hangar_cache(window: &web_sys::Window) -> Option<Cache> {
    let caches = window.caches().ok()?;
    let val = JsFuture::from(caches.open(HANGAR_CACHE_NAME)).await.ok()?;
    val.dyn_into::<Cache>().ok()
}

async fn response_to_vec(resp: &Response) -> Result<Vec<u8>, String> {
    let promise = resp
        .array_buffer()
        .map_err(|err| format!("array_buffer failed: {err:?}"))?;
    let buf = JsFuture::from(promise)
        .await
        .map_err(|err| format!("reading response body failed: {err:?}"))?;
    Ok(Uint8Array::new(&buf).to_vec())
}
