//! Session `UserStore` (`Application Support/flightdeck-user.redb`) lifecycle, automatic
//! `FlightStore` persistence, and non-CRDT `local_only_state` accessors.

use super::FlightDeckSession;
use crate::flight::FlightStore;
use flightdeck_ownship::error::FlightDeckError;
use flightdeck_store::{UserStore, UserWriteBatch};

const NS_FLIGHT_STORE: &str = "flight_store";
const KEY_FLIGHT_STORE_V1: &str = "active_v1";

impl FlightDeckSession {
    /// Opens `Application Support/flightdeck-user.redb` and restores saved [`FlightStore`].
    ///
    /// # Errors
    ///
    /// Returns [`FlightDeckError::Airmass`] if opening or restoring `UserStore` fails.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_user_store(
        &mut self,
        path: impl AsRef<std::path::Path>,
    ) -> Result<(), FlightDeckError> {
        let store = UserStore::open(path).map_err(|err| FlightDeckError::Airmass {
            reason: format!("UserStore open failed: {err}"),
        })?;
        self.attach_user_store(store)
    }

    /// Initializes an in-memory [`UserStore`] on the session (used on `wasm32` and in tests).
    ///
    /// # Errors
    ///
    /// Returns [`FlightDeckError::Airmass`] if initialization fails.
    pub fn open_in_memory_user_store(&mut self) -> Result<(), FlightDeckError> {
        let store = UserStore::in_memory().map_err(|err| FlightDeckError::Airmass {
            reason: format!("in-memory UserStore failed: {err}"),
        })?;
        self.attach_user_store(store)
    }

    fn attach_user_store(&mut self, store: UserStore) -> Result<(), FlightDeckError> {
        if let Ok(Some(bytes)) = store.get_local_state(NS_FLIGHT_STORE, KEY_FLIGHT_STORE_V1)
            && let Ok(text) = std::str::from_utf8(&bytes)
            && let Ok(parsed) = FlightStore::from_json(text)
        {
            self.flights = parsed;
        } else if !self.flights.flights.is_empty() {
            let encoded = self.flights.to_json().into_bytes();
            drop(store.put_local_state(NS_FLIGHT_STORE, KEY_FLIGHT_STORE_V1, encoded));
        }
        self.user_store = Some(store);
        Ok(())
    }

    pub(super) fn persist_flight_store(&self) {
        let Some(store) = &self.user_store else {
            return;
        };
        let encoded = self.flights.to_json().into_bytes();
        let mut batch = UserWriteBatch::default();
        UserStore::stage_local_state(&mut batch, NS_FLIGHT_STORE, KEY_FLIGHT_STORE_V1, encoded);
        drop(store.apply_batch(&batch));
    }

    /// Reads an entry from non-CRDT `local_only_state` in `UserStore`.
    #[must_use]
    pub fn user_local_state_get(&self, namespace: &str, key: &str) -> Option<Vec<u8>> {
        let store = self.user_store.as_ref()?;
        store.get_local_state(namespace, key).ok().flatten()
    }

    /// Writes an entry to non-CRDT `local_only_state` in `UserStore`.
    ///
    /// # Errors
    ///
    /// Returns [`FlightDeckError::Airmass`] if no `UserStore` is open or the write fails.
    pub fn user_local_state_put(
        &self,
        namespace: &str,
        key: &str,
        value: Vec<u8>,
    ) -> Result<(), FlightDeckError> {
        let Some(store) = &self.user_store else {
            return Err(FlightDeckError::Airmass {
                reason: "UserStore is not open".to_owned(),
            });
        };
        store
            .put_local_state(namespace, key, value)
            .map_err(|err| FlightDeckError::Airmass {
                reason: format!("UserStore local_state write failed: {err}"),
            })
    }

    /// Read-only access to the active [`UserStore`], when opened.
    #[must_use]
    pub const fn user_store(&self) -> Option<&UserStore> {
        self.user_store.as_ref()
    }

    /// Builds a serialized [`flightdeck_store::SyncPushRequest`] for `(user_id, doc_id)`.
    ///
    /// # Errors
    ///
    /// Returns [`FlightDeckError::Airmass`] if `UserStore` is closed or building/encoding fails.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn sync_build_push_json(
        &self,
        user_id: &str,
        doc_id: &str,
    ) -> Result<String, FlightDeckError> {
        let Some(store) = &self.user_store else {
            return Err(FlightDeckError::Airmass {
                reason: "UserStore is not open".to_owned(),
            });
        };
        let push =
            store
                .build_sync_push(user_id, doc_id)
                .map_err(|err| FlightDeckError::Airmass {
                    reason: format!("build_sync_push failed: {err}"),
                })?;
        serde_json::to_string(&push).map_err(|err| FlightDeckError::Airmass {
            reason: format!("encode SyncPushRequest failed: {err}"),
        })
    }

    /// Applies a serialized [`flightdeck_store::SyncPullResponse`] atomically into [`UserStore`]
    /// and returns the converged CRDT document JSON.
    ///
    /// # Errors
    ///
    /// Returns [`FlightDeckError::Airmass`] if `UserStore` is closed, JSON is invalid, or apply fails.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn sync_apply_pull_json(
        &self,
        user_id: &str,
        pull_json: &str,
    ) -> Result<String, FlightDeckError> {
        let Some(store) = &self.user_store else {
            return Err(FlightDeckError::Airmass {
                reason: "UserStore is not open".to_owned(),
            });
        };
        let resp: flightdeck_store::SyncPullResponse =
            serde_json::from_str(pull_json).map_err(|err| FlightDeckError::Airmass {
                reason: format!("decode SyncPullResponse failed: {err}"),
            })?;
        let merged =
            store
                .apply_sync_pull(user_id, &resp)
                .map_err(|err| FlightDeckError::Airmass {
                    reason: format!("apply_sync_pull failed: {err}"),
                })?;
        serde_json::to_string(&merged).map_err(|err| FlightDeckError::Airmass {
            reason: format!("encode merged CRDT doc failed: {err}"),
        })
    }
}
