//! `UserStore`-backed repository for `icao-fpl` (`PilotProfile`, `UserVehicle`,
//! `FlightPlanRecord` drafts), with strict isolation of authoritative ATC `FilingState`
//! in `local_only_state` and one-time smooth migration from legacy `JsonDirStore`.

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
pub mod crdt_sync;

use std::path::PathBuf;

use flightdeck_store::{StoreError, UserStore, UserWriteBatch};
use icao_fpl::{
    AircraftStore, AlternateRoutePlan, DcFrzCall, FilingState, FlightPlanRecord, FlightPlanStore,
    IcaoFlightPlan, JsonDirStore, PilotProfile, PilotProfileStore, PlanId, PlanNavExtensions,
    StandbyPlanSlot, StoreError as FplStoreError, UserId, UserVehicle, VehicleId,
};
use serde::{Deserialize, Serialize};

const NS_FPL_DRAFTS: &str = "fpl_drafts";
const NS_ATC_FILING: &str = "atc_filing_status";
/// The pilot's own notes on calls to Washington Center. They stay on this device, because another
/// one would show them as a state of the plan.
const NS_DC_FRZ_CALL: &str = "dc_frz_call";
const NS_MIGRATION: &str = "migration";
#[cfg(not(target_arch = "wasm32"))]
const USER_STORE_FILENAME: &str = "flightdeck-user.redb";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct FlightPlanDraftRecord {
    id: PlanId,
    owner_user_id: UserId,
    aircraft_id: VehicleId,
    linked_nav_route_id: Option<String>,
    plan: IcaoFlightPlan,
    #[serde(default)]
    standby: Option<StandbyPlanSlot>,
    #[serde(default)]
    alternate_1_route: Option<AlternateRoutePlan>,
    #[serde(default)]
    alternate_2_route: Option<AlternateRoutePlan>,
    #[serde(default)]
    nav_extensions: PlanNavExtensions,
    created_at_unix: i64,
    updated_at_unix: i64,
}

/// What this device knows about a plan and never syncs.
struct LocalPlanState {
    filing: FilingState,
    dc_frz_call: Option<DcFrzCall>,
}

impl FlightPlanDraftRecord {
    fn from_record(record: &FlightPlanRecord) -> Self {
        Self {
            id: record.id.clone(),
            owner_user_id: record.owner_user_id.clone(),
            aircraft_id: record.aircraft_id.clone(),
            linked_nav_route_id: record.linked_nav_route_id.clone(),
            plan: record.plan.clone(),
            standby: record.standby.clone(),
            alternate_1_route: record.alternate_1_route.clone(),
            alternate_2_route: record.alternate_2_route.clone(),
            nav_extensions: record.nav_extensions.clone(),
            created_at_unix: record.created_at_unix,
            updated_at_unix: record.updated_at_unix,
        }
    }

    fn into_record(self, local: LocalPlanState) -> FlightPlanRecord {
        FlightPlanRecord {
            id: self.id,
            owner_user_id: self.owner_user_id,
            aircraft_id: self.aircraft_id,
            linked_nav_route_id: self.linked_nav_route_id,
            plan: self.plan,
            standby: self.standby,
            alternate_1_route: self.alternate_1_route,
            alternate_2_route: self.alternate_2_route,
            nav_extensions: self.nav_extensions,
            dc_frz_call: local.dc_frz_call,
            filing: local.filing,
            created_at_unix: self.created_at_unix,
            updated_at_unix: self.updated_at_unix,
        }
    }
}

/// Persistent `UserStore`-backed repository for pilot profiles, aircraft fleets, and flight plans.
///
/// Safety hard red line: `FilingState` (`Proposed`/`Active`/`Closed`/`Overdue` + `FiledPlanMeta`)
/// is stored strictly in `TABLE_LOCAL_ONLY_STATE` under namespace `"atc_filing_status"` and never
/// embedded inside CRDT draft records.
pub struct UserStoreFplRepo {
    store: UserStore,
    legacy_dir: Option<PathBuf>,
}

impl UserStoreFplRepo {
    /// Opens `{base_dir}/flightdeck-user.redb` and enables one-time migration from `JsonDirStore`.
    ///
    /// # Errors
    ///
    /// Returns [`FplStoreError`] if creating `base_dir` or opening `UserStore` fails.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_in_dir(base_dir: impl AsRef<Path>) -> Result<Self, FplStoreError> {
        let dir = base_dir.as_ref();
        std::fs::create_dir_all(dir)?;
        let db_path = dir.join(USER_STORE_FILENAME);
        let store = UserStore::open(&db_path).map_err(map_store_err)?;
        Ok(Self {
            store,
            legacy_dir: Some(dir.to_path_buf()),
        })
    }

    /// Creates an in-memory [`UserStoreFplRepo`] (used on `wasm32` and in unit tests).
    ///
    /// # Errors
    ///
    /// Returns [`FplStoreError`] on store initialization failure.
    pub fn in_memory() -> Result<Self, FplStoreError> {
        let store = UserStore::in_memory().map_err(map_store_err)?;
        Ok(Self {
            store,
            legacy_dir: None,
        })
    }

    /// Wraps an already-opened [`UserStore`] without legacy directory migration.
    #[must_use]
    pub const fn from_store(store: UserStore) -> Self {
        Self {
            store,
            legacy_dir: None,
        }
    }

    /// Read-only access to the underlying [`UserStore`] (used in tests to verify isolation).
    #[must_use]
    pub const fn store(&self) -> &UserStore {
        &self.store
    }

    fn ensure_migrated(&self, user_id: &UserId) -> Result<(), FplStoreError> {
        let Some(legacy_dir) = &self.legacy_dir else {
            return Ok(());
        };
        let marker_key = format!("json_dir_v1:{}", user_id.storage_slug());
        if self
            .store
            .get_local_state(NS_MIGRATION, &marker_key)
            .map_err(map_store_err)?
            .is_some()
        {
            return Ok(());
        }

        let legacy = JsonDirStore::new(legacy_dir);
        let mut batch = UserWriteBatch::default();

        if let Some(profile) = legacy.load_pilot_profile(user_id)? {
            let bytes = serde_json::to_vec(&profile)?;
            UserStore::stage_local_state(&mut batch, NS_FPL_DRAFTS, &profile_key(user_id), bytes);
        }
        let vehicles = legacy.list_vehicles(user_id)?;
        if !vehicles.is_empty() {
            let bytes = serde_json::to_vec(&vehicles)?;
            UserStore::stage_local_state(&mut batch, NS_FPL_DRAFTS, &vehicles_key(user_id), bytes);
        }
        let plans = legacy.list_plans(user_id)?;
        if !plans.is_empty() {
            stage_all_plans_and_filing(&mut batch, user_id, &plans)?;
        }

        UserStore::stage_local_state(&mut batch, NS_MIGRATION, &marker_key, b"1".to_vec());
        self.store.apply_batch(&batch).map_err(map_store_err)?;
        Ok(())
    }

    fn load_draft_plans(
        &self,
        user_id: &UserId,
    ) -> Result<Vec<FlightPlanDraftRecord>, FplStoreError> {
        self.ensure_migrated(user_id)?;
        let raw = self
            .store
            .get_local_state(NS_FPL_DRAFTS, &plans_key(user_id))
            .map_err(map_store_err)?;
        match raw {
            Some(bytes) => Ok(serde_json::from_slice(&bytes)?),
            None => Ok(Vec::new()),
        }
    }

    fn load_local_state(
        &self,
        user_id: &UserId,
        plan_id: &PlanId,
    ) -> Result<LocalPlanState, FplStoreError> {
        let key = plan_state_key(user_id, plan_id);
        let read = |namespace| {
            self.store
                .get_local_state(namespace, &key)
                .map_err(map_store_err)
        };
        Ok(LocalPlanState {
            filing: match read(NS_ATC_FILING)? {
                Some(bytes) => serde_json::from_slice(&bytes)?,
                None => FilingState::Draft,
            },
            dc_frz_call: match read(NS_DC_FRZ_CALL)? {
                Some(bytes) => Some(serde_json::from_slice(&bytes)?),
                None => None,
            },
        })
    }
}

impl PilotProfileStore for UserStoreFplRepo {
    type Error = FplStoreError;

    fn load_pilot_profile(&self, user_id: &UserId) -> Result<Option<PilotProfile>, Self::Error> {
        self.ensure_migrated(user_id)?;
        match self
            .store
            .get_local_state(NS_FPL_DRAFTS, &profile_key(user_id))
            .map_err(map_store_err)?
        {
            Some(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            None => Ok(None),
        }
    }

    fn save_pilot_profile(&self, profile: &PilotProfile) -> Result<(), Self::Error> {
        self.ensure_migrated(&profile.user_id)?;
        let bytes = serde_json::to_vec(profile)?;
        self.store
            .put_local_state(NS_FPL_DRAFTS, &profile_key(&profile.user_id), bytes)
            .map_err(map_store_err)?;
        #[cfg(not(target_arch = "wasm32"))]
        crdt_sync::record_profile(&self.store, profile);
        Ok(())
    }
}

impl AircraftStore for UserStoreFplRepo {
    type Error = FplStoreError;

    fn list_vehicles(&self, user_id: &UserId) -> Result<Vec<UserVehicle>, Self::Error> {
        self.ensure_migrated(user_id)?;
        match self
            .store
            .get_local_state(NS_FPL_DRAFTS, &vehicles_key(user_id))
            .map_err(map_store_err)?
        {
            Some(bytes) => Ok(serde_json::from_slice(&bytes)?),
            None => Ok(Vec::new()),
        }
    }

    fn upsert_vehicle(&self, vehicle: UserVehicle) -> Result<Vec<UserVehicle>, Self::Error> {
        let mut list = self.list_vehicles(&vehicle.owner_user_id)?;
        if vehicle.is_default {
            for item in &mut list {
                item.is_default = false;
            }
        }
        if let Some(existing) = list.iter_mut().find(|v| v.id == vehicle.id) {
            *existing = vehicle.clone();
        } else {
            list.push(vehicle.clone());
        }
        normalize_default_vehicle(&mut list);
        let bytes = serde_json::to_vec(&list)?;
        self.store
            .put_local_state(NS_FPL_DRAFTS, &vehicles_key(&vehicle.owner_user_id), bytes)
            .map_err(map_store_err)?;
        #[cfg(not(target_arch = "wasm32"))]
        crdt_sync::record_vehicle_upsert(&self.store, &vehicle);
        Ok(list)
    }

    fn set_default_vehicle(
        &self,
        user_id: &UserId,
        vehicle_id: &VehicleId,
    ) -> Result<Vec<UserVehicle>, Self::Error> {
        let mut list = self.list_vehicles(user_id)?;
        if !list.iter().any(|v| &v.id == vehicle_id) {
            return Ok(list);
        }
        for v in &mut list {
            v.is_default = &v.id == vehicle_id;
        }
        let bytes = serde_json::to_vec(&list)?;
        self.store
            .put_local_state(NS_FPL_DRAFTS, &vehicles_key(user_id), bytes)
            .map_err(map_store_err)?;
        #[cfg(not(target_arch = "wasm32"))]
        crdt_sync::record_fleet_defaults(&self.store, user_id, &list);
        Ok(list)
    }

    fn delete_vehicle(
        &self,
        user_id: &UserId,
        vehicle_id: &VehicleId,
    ) -> Result<Vec<UserVehicle>, Self::Error> {
        let mut list = self.list_vehicles(user_id)?;
        list.retain(|v| &v.id != vehicle_id);
        normalize_default_vehicle(&mut list);
        let bytes = serde_json::to_vec(&list)?;
        self.store
            .put_local_state(NS_FPL_DRAFTS, &vehicles_key(user_id), bytes)
            .map_err(map_store_err)?;
        #[cfg(not(target_arch = "wasm32"))]
        crdt_sync::record_vehicle_delete(&self.store, user_id, vehicle_id.as_str());
        Ok(list)
    }
}

impl FlightPlanStore for UserStoreFplRepo {
    type Error = FplStoreError;

    fn list_plans(&self, user_id: &UserId) -> Result<Vec<FlightPlanRecord>, Self::Error> {
        let drafts = self.load_draft_plans(user_id)?;
        let mut out = Vec::with_capacity(drafts.len());
        for draft in drafts {
            let local = self.load_local_state(user_id, &draft.id)?;
            out.push(draft.into_record(local));
        }
        out.sort_by_key(|a| std::cmp::Reverse(a.updated_at_unix));
        Ok(out)
    }

    fn get_plan(
        &self,
        user_id: &UserId,
        plan_id: &PlanId,
    ) -> Result<Option<FlightPlanRecord>, Self::Error> {
        let drafts = self.load_draft_plans(user_id)?;
        let Some(draft) = drafts.into_iter().find(|p| &p.id == plan_id) else {
            return Ok(None);
        };
        let local = self.load_local_state(user_id, &draft.id)?;
        Ok(Some(draft.into_record(local)))
    }

    fn upsert_plan(&self, record: FlightPlanRecord) -> Result<(), Self::Error> {
        let mut drafts = self.load_draft_plans(&record.owner_user_id)?;
        let draft = FlightPlanDraftRecord::from_record(&record);
        if let Some(existing) = drafts.iter_mut().find(|p| p.id == draft.id) {
            *existing = draft;
        } else {
            drafts.push(draft);
        }
        let mut batch = UserWriteBatch::default();
        let drafts_bytes = serde_json::to_vec(&drafts)?;
        UserStore::stage_local_state(
            &mut batch,
            NS_FPL_DRAFTS,
            &plans_key(&record.owner_user_id),
            drafts_bytes,
        );
        stage_plan_state(&mut batch, &record.owner_user_id, &record)?;
        self.store.apply_batch(&batch).map_err(map_store_err)?;
        #[cfg(not(target_arch = "wasm32"))]
        crdt_sync::record_plan_draft(&self.store, &record);
        Ok(())
    }

    fn delete_plan_raw(&self, user_id: &UserId, plan_id: &PlanId) -> Result<bool, Self::Error> {
        let mut drafts = self.load_draft_plans(user_id)?;
        let before = drafts.len();
        drafts.retain(|p| &p.id != plan_id);
        if drafts.len() == before {
            return Ok(false);
        }
        let mut batch = UserWriteBatch::default();
        let drafts_bytes = serde_json::to_vec(&drafts)?;
        UserStore::stage_local_state(&mut batch, NS_FPL_DRAFTS, &plans_key(user_id), drafts_bytes);
        for namespace in [NS_ATC_FILING, NS_DC_FRZ_CALL] {
            UserStore::stage_local_state_delete(
                &mut batch,
                namespace,
                &plan_state_key(user_id, plan_id),
            );
        }
        self.store.apply_batch(&batch).map_err(map_store_err)?;
        #[cfg(not(target_arch = "wasm32"))]
        crdt_sync::record_plan_delete(&self.store, user_id, plan_id.as_str());
        Ok(true)
    }
}

fn stage_all_plans_and_filing(
    batch: &mut UserWriteBatch,
    user_id: &UserId,
    plans: &[FlightPlanRecord],
) -> Result<(), FplStoreError> {
    let mut drafts = Vec::with_capacity(plans.len());
    for record in plans {
        drafts.push(FlightPlanDraftRecord::from_record(record));
        stage_plan_state(batch, user_id, record)?;
    }
    let drafts_bytes = serde_json::to_vec(&drafts)?;
    UserStore::stage_local_state(batch, NS_FPL_DRAFTS, &plans_key(user_id), drafts_bytes);
    Ok(())
}

fn stage_plan_state(
    batch: &mut UserWriteBatch,
    user_id: &UserId,
    record: &FlightPlanRecord,
) -> Result<(), FplStoreError> {
    let key = plan_state_key(user_id, &record.id);
    let filing = serde_json::to_vec(&record.filing)?;
    UserStore::stage_local_state(batch, NS_ATC_FILING, &key, filing);
    match &record.dc_frz_call {
        Some(call) => {
            let bytes = serde_json::to_vec(call)?;
            UserStore::stage_local_state(batch, NS_DC_FRZ_CALL, &key, bytes);
        }
        None => UserStore::stage_local_state_delete(batch, NS_DC_FRZ_CALL, &key),
    }
    Ok(())
}

fn normalize_default_vehicle(list: &mut [UserVehicle]) {
    if list.is_empty() {
        return;
    }
    let mut seen_default = false;
    for v in list.iter_mut() {
        if v.is_default {
            if seen_default {
                v.is_default = false;
            } else {
                seen_default = true;
            }
        }
    }
    if !seen_default && let Some(first) = list.first_mut() {
        first.is_default = true;
    }
}

pub(super) fn profile_key(user_id: &UserId) -> String {
    format!("{}:profile", user_id.storage_slug())
}

pub(super) fn vehicles_key(user_id: &UserId) -> String {
    format!("{}:vehicles", user_id.storage_slug())
}

pub(super) fn plans_key(user_id: &UserId) -> String {
    format!("{}:plans", user_id.storage_slug())
}

fn plan_state_key(user_id: &UserId, plan_id: &PlanId) -> String {
    format!("{}:{}", user_id.storage_slug(), plan_id.as_str())
}

fn map_store_err(err: StoreError) -> FplStoreError {
    FplStoreError::Io(std::io::Error::other(err.to_string()))
}
