//! Per-user atomic JSON directory persistence (`JsonDirStore`) with enforced F-03/F-04 deletion guards.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::StoreError;
use crate::identity::{PilotProfile, UserId};
use crate::plan::{FlightPlanRecord, PlanId};
use crate::traits::{FlightPlanRepository, VehicleRepository};
use crate::vehicle::{UserVehicle, VehicleId};

/// Filesystem-backed per-user repository persisting pilot profiles, aircraft, and flight plans across restarts (D-01).
#[derive(Clone, Debug)]
pub struct JsonDirStore {
    root: PathBuf,
}

impl JsonDirStore {
    /// Opens or creates a store rooted at `root`.
    #[must_use]
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_path_buf(),
        }
    }

    /// Loads the [`PilotProfile`] for `user_id`, or `None` if not yet saved.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on I/O or JSON decoding failures.
    pub fn load_pilot_profile(&self, user_id: &UserId) -> Result<Option<PilotProfile>, StoreError> {
        let path = self.user_dir(user_id).join("pilot.json");
        if !path.exists() {
            return Ok(None);
        }
        let data = fs::read(&path)?;
        let parsed: PilotProfile = serde_json::from_slice(&data)?;
        Ok(Some(parsed))
    }

    /// Saves the [`PilotProfile`] atomically under `profile.user_id`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on I/O or JSON encoding failures.
    pub fn save_pilot_profile(&self, profile: &PilotProfile) -> Result<(), StoreError> {
        let path = self.user_dir(&profile.user_id).join("pilot.json");
        write_json_atomic(&path, profile)
    }

    /// Sets `vehicle_id` as the default aircraft for `user_id`.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] on I/O or JSON errors.
    pub fn set_default_vehicle(
        &self,
        user_id: &UserId,
        vehicle_id: &VehicleId,
    ) -> Result<Vec<UserVehicle>, StoreError> {
        let mut list = self.list_vehicles(user_id)?;
        if !list.iter().any(|v| &v.id == vehicle_id) {
            return Ok(list);
        }
        for v in &mut list {
            v.is_default = &v.id == vehicle_id;
        }
        let path = self.user_dir(user_id).join("vehicles.json");
        write_json_atomic(&path, &list)?;
        Ok(list)
    }

    fn user_dir(&self, user_id: &UserId) -> PathBuf {
        self.root.join(user_id.storage_slug())
    }
}

impl VehicleRepository for JsonDirStore {
    type Error = StoreError;

    fn list_vehicles(&self, user_id: &UserId) -> Result<Vec<UserVehicle>, Self::Error> {
        let path = self.user_dir(user_id).join("vehicles.json");
        read_json_list_or_empty(&path)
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
        let path = self.user_dir(&vehicle.owner_user_id).join("vehicles.json");
        write_json_atomic(&path, &list)?;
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
        let path = self.user_dir(user_id).join("vehicles.json");
        write_json_atomic(&path, &list)?;
        Ok(list)
    }
}

impl FlightPlanRepository for JsonDirStore {
    type Error = StoreError;

    fn list_plans(&self, user_id: &UserId) -> Result<Vec<FlightPlanRecord>, Self::Error> {
        let path = self.user_dir(user_id).join("plans.json");
        let mut list: Vec<FlightPlanRecord> = read_json_list_or_empty(&path)?;
        list.sort_by_key(|a| std::cmp::Reverse(a.updated_at_unix));
        Ok(list)
    }

    fn get_plan(
        &self,
        user_id: &UserId,
        plan_id: &PlanId,
    ) -> Result<Option<FlightPlanRecord>, Self::Error> {
        let list = self.list_plans(user_id)?;
        Ok(list.into_iter().find(|p| &p.id == plan_id))
    }

    fn upsert_plan(&self, record: FlightPlanRecord) -> Result<(), Self::Error> {
        let mut list = self.list_plans(&record.owner_user_id)?;
        if let Some(existing) = list.iter_mut().find(|p| p.id == record.id) {
            *existing = record.clone();
        } else {
            list.push(record.clone());
        }
        let path = self.user_dir(&record.owner_user_id).join("plans.json");
        write_json_atomic(&path, &list)
    }

    fn delete_plan_raw(&self, user_id: &UserId, plan_id: &PlanId) -> Result<bool, Self::Error> {
        let mut list = self.list_plans(user_id)?;
        let before = list.len();
        list.retain(|p| &p.id != plan_id);
        if list.len() == before {
            return Ok(false);
        }
        let path = self.user_dir(user_id).join("plans.json");
        write_json_atomic(&path, &list)?;
        Ok(true)
    }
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

fn read_json_list_or_empty<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>, StoreError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let data = fs::read(path)?;
    let list: Vec<T> = serde_json::from_slice(&data)?;
    Ok(list)
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), StoreError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(value)?;
    let tmp_name = format!(
        ".{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("store")
    );
    let tmp_path = path.with_file_name(tmp_name);
    fs::write(&tmp_path, bytes)?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}
