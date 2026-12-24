//! Loro CRDT mutation recording, initial local seeding, and convergence projection for `icao-fpl`.
//!
//! Safety hard red line: `plans` syncs ONLY `FlightPlanDraftRecord` (zero `filing` and
//! `dc_frz_call` fields). [`project_loro_to_fpl_cache`] writes strictly to `NS_FPL_DRAFTS` and
//! never touches `NS_ATC_FILING` (`atc_filing_status`) or `NS_DC_FRZ_CALL` (`dc_frz_call`).

use std::collections::BTreeMap;

use flightdeck_store::e2ee;
use flightdeck_store::{StoreError, UserStore};
use icao_fpl::{FlightPlanRecord, PilotProfile, UserId, UserVehicle};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value as JsonValue};

use super::{FlightPlanDraftRecord, NS_FPL_DRAFTS, plans_key, profile_key, vehicles_key};

/// Canonical document ID for pilot profile CRDT state.
pub const DOC_PROFILE: &str = "profile";
/// Canonical document ID for user aircraft fleet CRDT state.
pub const DOC_FLEET: &str = "fleet";
/// Canonical document ID for editable ICAO flight plan drafts (no ATC filing status).
pub const DOC_PLANS: &str = "plans";

/// Normalizes a user ID into the slug shared across `UserStore` Loro keys and `NS_FPL_DRAFTS`.
#[must_use]
pub fn sync_user_key(user_id: &str) -> String {
    UserId::new(user_id).map_or_else(|_| "local-draft-user".to_owned(), |u| u.storage_slug())
}

/// Records a `PilotProfile` update in Loro doc `"profile"` using a random UUID v4 `op_id`.
pub(super) fn record_profile(store: &UserStore, profile: &PilotProfile) {
    let uid = profile.user_id.storage_slug();
    drop(write_struct_to_loro(
        store,
        &uid,
        DOC_PROFILE,
        &["profile"],
        profile,
        false,
    ));
}

/// Records a `UserVehicle` upsert in Loro doc `"fleet"` using a random UUID v4 `op_id`.
pub(super) fn record_vehicle_upsert(store: &UserStore, vehicle: &UserVehicle) {
    let uid = vehicle.owner_user_id.storage_slug();
    drop(write_struct_to_loro(
        store,
        &uid,
        DOC_FLEET,
        &["vehicles", vehicle.id.as_str()],
        vehicle,
        true,
    ));
}

/// Records updated `is_default` flags across a user's fleet in Loro doc `"fleet"`.
pub(super) fn record_fleet_defaults(store: &UserStore, user_id: &UserId, list: &[UserVehicle]) {
    let uid = user_id.storage_slug();
    for vehicle in list {
        if let Ok(op_id) = e2ee::random_uuid_v4() {
            let fields = [("is_default", JsonValue::Bool(vehicle.is_default))];
            drop(store.mutate_loro_map_fields(
                &uid,
                DOC_FLEET,
                &["vehicles", vehicle.id.as_str()],
                &fields,
                &op_id,
            ));
        }
    }
}

/// Records a soft-deletion tombstone for `vehicle_id` in Loro doc `"fleet"`.
pub(super) fn record_vehicle_delete(store: &UserStore, user_id: &UserId, vehicle_id: &str) {
    let uid = user_id.storage_slug();
    if let Ok(op_id) = e2ee::random_uuid_v4() {
        let fields = [("_deleted", JsonValue::Bool(true))];
        drop(store.mutate_loro_map_fields(
            &uid,
            DOC_FLEET,
            &["vehicles", vehicle_id],
            &fields,
            &op_id,
        ));
    }
}

/// Records a `FlightPlanRecord` draft (strictly excluding `filing`) in Loro doc `"plans"`.
pub(super) fn record_plan_draft(store: &UserStore, record: &FlightPlanRecord) {
    let uid = record.owner_user_id.storage_slug();
    let draft = FlightPlanDraftRecord::from_record(record);
    drop(write_struct_to_loro(
        store,
        &uid,
        DOC_PLANS,
        &["drafts", draft.id.as_str()],
        &draft,
        true,
    ));
}

/// Records a soft-deletion tombstone for a draft flight plan in Loro doc `"plans"`.
pub(super) fn record_plan_delete(store: &UserStore, user_id: &UserId, plan_id: &str) {
    let uid = user_id.storage_slug();
    if let Ok(op_id) = e2ee::random_uuid_v4() {
        let fields = [("_deleted", JsonValue::Bool(true))];
        drop(store.mutate_loro_map_fields(&uid, DOC_PLANS, &["drafts", plan_id], &fields, &op_id));
    }
}

/// Seeds Loro snapshot & pending ops once from existing `NS_FPL_DRAFTS` when Loro is empty.
///
/// # Errors
///
/// Returns [`StoreError`] on storage or Loro encode errors.
pub fn seed_loro_from_local_if_empty(
    store: &UserStore,
    user_id: &str,
    doc_id: &str,
) -> Result<(), StoreError> {
    let slug = sync_user_key(user_id);
    if store.get_loro_snapshot(&slug, doc_id)?.is_some()
        || store.pending_op_count(&slug, doc_id)? > 0
    {
        return Ok(());
    }
    let Ok(uid) = UserId::new(slug.as_str()) else {
        return Ok(());
    };
    match doc_id {
        DOC_PROFILE => {
            if let Some(bytes) = store.get_local_state(NS_FPL_DRAFTS, &profile_key(&uid))?
                && let Ok(profile) = serde_json::from_slice::<PilotProfile>(&bytes)
            {
                write_struct_to_loro(store, &slug, DOC_PROFILE, &["profile"], &profile, false)?;
            }
        }
        DOC_FLEET => {
            if let Some(bytes) = store.get_local_state(NS_FPL_DRAFTS, &vehicles_key(&uid))?
                && let Ok(vehicles) = serde_json::from_slice::<Vec<UserVehicle>>(&bytes)
            {
                for v in &vehicles {
                    write_struct_to_loro(
                        store,
                        &slug,
                        DOC_FLEET,
                        &["vehicles", v.id.as_str()],
                        v,
                        true,
                    )?;
                }
            }
        }
        DOC_PLANS => {
            if let Some(bytes) = store.get_local_state(NS_FPL_DRAFTS, &plans_key(&uid))?
                && let Ok(drafts) = serde_json::from_slice::<Vec<FlightPlanDraftRecord>>(&bytes)
            {
                for draft in &drafts {
                    write_struct_to_loro(
                        store,
                        &slug,
                        DOC_PLANS,
                        &["drafts", draft.id.as_str()],
                        draft,
                        true,
                    )?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// Projects converged Loro JSON back into `NS_FPL_DRAFTS` (never touching `NS_ATC_FILING`).
///
/// Returns `true` when the materialized local cache changed.
///
/// # Errors
///
/// Returns [`StoreError`] on database read/write or JSON encoding failure.
pub fn project_loro_to_fpl_cache(
    store: &UserStore,
    user_id: &str,
    doc_id: &str,
    merged: &JsonValue,
) -> Result<bool, StoreError> {
    let slug = sync_user_key(user_id);
    let Ok(uid) = UserId::new(slug.as_str()) else {
        return Ok(false);
    };
    match doc_id {
        DOC_PROFILE => project_profile(store, &uid, merged),
        DOC_FLEET => project_fleet(store, &uid, merged),
        DOC_PLANS => project_plans(store, &uid, merged),
        _ => Ok(false),
    }
}

fn write_struct_to_loro<T: Serialize>(
    store: &UserStore,
    uid: &str,
    doc_id: &str,
    map_path: &[&str],
    value: &T,
    mark_alive: bool,
) -> Result<(), StoreError> {
    let json = serde_json::to_value(value).map_err(|e| StoreError::Encode(e.to_string()))?;
    let JsonValue::Object(map) = json else {
        return Err(StoreError::Encode("expected JSON object".to_owned()));
    };
    let mut fields: Vec<(&str, JsonValue)> = Vec::with_capacity(map.len().saturating_add(1));
    for (k, v) in &map {
        fields.push((k.as_str(), v.clone()));
    }
    if mark_alive {
        fields.push(("_deleted", JsonValue::Bool(false)));
    }
    let op_id = e2ee::random_uuid_v4()?;
    store.mutate_loro_map_fields(uid, doc_id, map_path, &fields, &op_id)?;
    Ok(())
}

fn project_profile(
    store: &UserStore,
    uid: &UserId,
    merged: &JsonValue,
) -> Result<bool, StoreError> {
    let Some(obj) = merged.get("profile").and_then(JsonValue::as_object) else {
        return Ok(false);
    };
    let Some(profile): Option<PilotProfile> = decode_loro_object(obj) else {
        return Ok(false);
    };
    let key = profile_key(uid);
    let encoded = serde_json::to_vec(&profile).map_err(|e| StoreError::Encode(e.to_string()))?;
    write_if_changed(store, &key, encoded)
}

fn project_fleet(store: &UserStore, uid: &UserId, merged: &JsonValue) -> Result<bool, StoreError> {
    let Some(vehicles_map) = merged.get("vehicles").and_then(JsonValue::as_object) else {
        return Ok(false);
    };
    let mut vehicles = BTreeMap::<String, UserVehicle>::new();
    for (id, entry) in vehicles_map {
        let Some(obj) = entry.as_object() else {
            continue;
        };
        if obj.get("_deleted").and_then(JsonValue::as_bool) == Some(true) {
            continue;
        }
        if let Some(v) = decode_loro_object::<UserVehicle>(obj) {
            vehicles.insert(id.clone(), v);
        }
    }
    let list: Vec<UserVehicle> = vehicles.into_values().collect();
    let key = vehicles_key(uid);
    let encoded = serde_json::to_vec(&list).map_err(|e| StoreError::Encode(e.to_string()))?;
    write_if_changed(store, &key, encoded)
}

fn project_plans(store: &UserStore, uid: &UserId, merged: &JsonValue) -> Result<bool, StoreError> {
    let Some(drafts_map) = merged.get("drafts").and_then(JsonValue::as_object) else {
        return Ok(false);
    };
    let mut drafts = BTreeMap::<String, FlightPlanDraftRecord>::new();
    for (id, entry) in drafts_map {
        let Some(obj) = entry.as_object() else {
            continue;
        };
        if obj.get("_deleted").and_then(JsonValue::as_bool) == Some(true) {
            continue;
        }
        if let Some(d) = decode_loro_object::<FlightPlanDraftRecord>(obj) {
            drafts.insert(id.clone(), d);
        }
    }
    let list: Vec<FlightPlanDraftRecord> = drafts.into_values().collect();
    let key = plans_key(uid);
    let encoded = serde_json::to_vec(&list).map_err(|e| StoreError::Encode(e.to_string()))?;
    write_if_changed(store, &key, encoded)
}

fn write_if_changed(store: &UserStore, key: &str, encoded: Vec<u8>) -> Result<bool, StoreError> {
    if store.get_local_state(NS_FPL_DRAFTS, key)?.as_deref() == Some(encoded.as_slice()) {
        return Ok(false);
    }
    store.put_local_state(NS_FPL_DRAFTS, key, encoded)?;
    Ok(true)
}

fn decode_loro_object<T: DeserializeOwned>(raw: &Map<String, JsonValue>) -> Option<T> {
    let mut clean = Map::with_capacity(raw.len());
    for (k, v) in raw {
        if k == "_deleted" {
            continue;
        }
        clean.insert(k.clone(), v.clone());
    }
    if let Ok(decoded) = serde_json::from_value(JsonValue::Object(clean.clone())) {
        return Some(decoded);
    }
    // Backward compatibility only for legacy snapshots written before arrays used native LoroList.
    let legacy = revive_legacy_json_value(&JsonValue::Object(clean));
    serde_json::from_value(legacy).ok()
}

fn revive_legacy_json_value(val: &JsonValue) -> JsonValue {
    match val {
        JsonValue::String(s) => {
            let t = s.trim();
            if (t.starts_with('[') && t.ends_with(']')) || (t.starts_with('{') && t.ends_with('}'))
            {
                serde_json::from_str(t).unwrap_or_else(|_| val.clone())
            } else {
                val.clone()
            }
        }
        JsonValue::Object(obj) => {
            let mut m = Map::with_capacity(obj.len());
            for (k, v) in obj {
                m.insert(k.clone(), revive_legacy_json_value(v));
            }
            JsonValue::Object(m)
        }
        other => other.clone(),
    }
}
