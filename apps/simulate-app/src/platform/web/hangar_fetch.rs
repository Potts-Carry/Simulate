//! Asynchronous browser fetcher and Cache API backing for `dist/hangar/*.simpack` archives.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use sim_pack::{SimpackArchive, install_runtime_pack, is_runtime_pack_installed};
use tracing::{info, warn};
use wasm_bindgen_futures::spawn_local;

use super::kept_files::KeptFiles;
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
    let archive = KeptFiles::open(HANGAR_CACHE_NAME)
        .await
        .read(&url, |bytes| {
            SimpackArchive::from_bytes(bytes).map_err(|err| err.to_string())
        })
        .await?;
    install_runtime_pack(pack_id, archive);
    Ok(())
}
