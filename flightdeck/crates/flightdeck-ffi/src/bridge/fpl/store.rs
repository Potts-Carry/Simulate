//! C-ABI entry points wrapping [`flightdeck_core::UserStoreFplRepo`] for user-scoped ACID persistence
//! (`Application Support/flightdeck-user.redb`) with automatic `JsonDirStore` migration.

use core::ffi::c_char;

use flightdeck_core::UserStoreFplRepo;
use icao_fpl::{
    AircraftStore, FlightPlanRecord, FlightPlanStore, PilotProfile, PilotProfileStore, PlanId,
    RemoveError, UserId, UserVehicle, VehicleId,
};
use serde_json::json;

use super::{json_err, json_ok, read_str};
use crate::bridge::FlightDeckByteBuffer;

/// Loads the [`PilotProfile`] for `user_id` under `base_dir` (`{"profile": ...}` or `{"profile": null}`).
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_store_load_pilot_json(
    base_dir: *const c_char,
    user_id: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(dir), Some(uid_s)) = (unsafe { read_str(base_dir) }, unsafe { read_str(user_id) })
    else {
        return json_err(
            "InvalidArgument",
            "base_dir or user_id is null or invalid UTF-8",
        );
    };
    let Ok(uid) = UserId::new(uid_s) else {
        return json_err("InvalidArgument", "user_id cannot be empty");
    };
    match UserStoreFplRepo::open_in_dir(dir).and_then(|repo| repo.load_pilot_profile(&uid)) {
        Ok(profile) => json_ok(&json!({ "profile": profile })),
        Err(err) => json_err("StoreError", err),
    }
}

/// Saves a [`PilotProfile`] JSON payload atomically under `base_dir`.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_store_save_pilot_json(
    base_dir: *const c_char,
    pilot_json: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(dir), Some(p_s)) = (unsafe { read_str(base_dir) }, unsafe {
        read_str(pilot_json)
    }) else {
        return json_err(
            "InvalidArgument",
            "base_dir or pilot_json is null or invalid UTF-8",
        );
    };
    let profile: PilotProfile = match serde_json::from_str(p_s) {
        Ok(p) => p,
        Err(err) => return json_err("InvalidJson", err),
    };
    match UserStoreFplRepo::open_in_dir(dir).and_then(|repo| repo.save_pilot_profile(&profile)) {
        Ok(()) => json_ok(&json!({ "saved": true })),
        Err(err) => json_err("StoreError", err),
    }
}

/// Lists all [`UserVehicle`] profiles belonging to `user_id`.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_store_list_vehicles_json(
    base_dir: *const c_char,
    user_id: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(dir), Some(uid_s)) = (unsafe { read_str(base_dir) }, unsafe { read_str(user_id) })
    else {
        return json_err(
            "InvalidArgument",
            "base_dir or user_id is null or invalid UTF-8",
        );
    };
    let Ok(uid) = UserId::new(uid_s) else {
        return json_err("InvalidArgument", "user_id cannot be empty");
    };
    match UserStoreFplRepo::open_in_dir(dir).and_then(|repo| repo.list_vehicles(&uid)) {
        Ok(vehicles) => json_ok(&json!({ "vehicles": vehicles })),
        Err(err) => json_err("StoreError", err),
    }
}

/// Upserts a [`UserVehicle`] JSON payload under its owning `owner_user_id`.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_store_upsert_vehicle_json(
    base_dir: *const c_char,
    vehicle_json: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(dir), Some(v_s)) = (unsafe { read_str(base_dir) }, unsafe {
        read_str(vehicle_json)
    }) else {
        return json_err(
            "InvalidArgument",
            "base_dir or vehicle_json is null or invalid UTF-8",
        );
    };
    let vehicle: UserVehicle = match serde_json::from_str(v_s) {
        Ok(v) => v,
        Err(err) => return json_err("InvalidJson", err),
    };
    match UserStoreFplRepo::open_in_dir(dir).and_then(|repo| repo.upsert_vehicle(vehicle)) {
        Ok(vehicles) => json_ok(&json!({ "vehicles": vehicles })),
        Err(err) => json_err("StoreError", err),
    }
}

/// Marks `vehicle_id` as the default aircraft for `user_id`.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_store_set_default_vehicle_json(
    base_dir: *const c_char,
    user_id: *const c_char,
    vehicle_id: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(dir), Some(uid_s), Some(vid_s)) = (
        unsafe { read_str(base_dir) },
        unsafe { read_str(user_id) },
        unsafe { read_str(vehicle_id) },
    ) else {
        return json_err("InvalidArgument", "null or invalid UTF-8 argument");
    };
    let (Ok(uid), Ok(vid)) = (UserId::new(uid_s), VehicleId::new(vid_s)) else {
        return json_err("InvalidArgument", "user_id and vehicle_id cannot be empty");
    };
    match UserStoreFplRepo::open_in_dir(dir).and_then(|repo| repo.set_default_vehicle(&uid, &vid)) {
        Ok(vehicles) => json_ok(&json!({ "vehicles": vehicles })),
        Err(err) => json_err("StoreError", err),
    }
}

/// Deletes `vehicle_id` for `user_id`.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_store_delete_vehicle_json(
    base_dir: *const c_char,
    user_id: *const c_char,
    vehicle_id: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(dir), Some(uid_s), Some(vid_s)) = (
        unsafe { read_str(base_dir) },
        unsafe { read_str(user_id) },
        unsafe { read_str(vehicle_id) },
    ) else {
        return json_err("InvalidArgument", "null or invalid UTF-8 argument");
    };
    let (Ok(uid), Ok(vid)) = (UserId::new(uid_s), VehicleId::new(vid_s)) else {
        return json_err("InvalidArgument", "user_id and vehicle_id cannot be empty");
    };
    match UserStoreFplRepo::open_in_dir(dir).and_then(|repo| repo.delete_vehicle(&uid, &vid)) {
        Ok(vehicles) => json_ok(&json!({ "vehicles": vehicles })),
        Err(err) => json_err("StoreError", err),
    }
}

/// Lists all [`FlightPlanRecord`] entries belonging to `user_id`.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_store_list_plans_json(
    base_dir: *const c_char,
    user_id: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(dir), Some(uid_s)) = (unsafe { read_str(base_dir) }, unsafe { read_str(user_id) })
    else {
        return json_err(
            "InvalidArgument",
            "base_dir or user_id is null or invalid UTF-8",
        );
    };
    let Ok(uid) = UserId::new(uid_s) else {
        return json_err("InvalidArgument", "user_id cannot be empty");
    };
    match UserStoreFplRepo::open_in_dir(dir).and_then(|repo| repo.list_plans(&uid)) {
        Ok(plans) => json_ok(&json!({ "plans": plans })),
        Err(err) => json_err("StoreError", err),
    }
}

/// Upserts a [`FlightPlanRecord`] JSON payload under its owning `owner_user_id`.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_store_upsert_plan_json(
    base_dir: *const c_char,
    plan_record_json: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(dir), Some(rec_s)) = (unsafe { read_str(base_dir) }, unsafe {
        read_str(plan_record_json)
    }) else {
        return json_err(
            "InvalidArgument",
            "base_dir or plan_record_json is null or invalid UTF-8",
        );
    };
    let record: FlightPlanRecord = match serde_json::from_str(rec_s) {
        Ok(r) => r,
        Err(err) => return json_err("InvalidJson", err),
    };
    match UserStoreFplRepo::open_in_dir(dir).and_then(|repo| repo.upsert_plan(record)) {
        Ok(()) => json_ok(&json!({ "saved": true })),
        Err(err) => json_err("StoreError", err),
    }
}

/// Removes `plan_id` for `user_id`, strictly enforcing `F-03` / `F-04` deletion guards.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_store_remove_plan_json(
    base_dir: *const c_char,
    user_id: *const c_char,
    plan_id: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(dir), Some(uid_s), Some(pid_s)) = (
        unsafe { read_str(base_dir) },
        unsafe { read_str(user_id) },
        unsafe { read_str(plan_id) },
    ) else {
        return json_err("InvalidArgument", "null or invalid UTF-8 argument");
    };
    let (Ok(uid), Ok(pid)) = (UserId::new(uid_s), PlanId::new(pid_s)) else {
        return json_err("InvalidArgument", "user_id and plan_id cannot be empty");
    };
    let repo = match UserStoreFplRepo::open_in_dir(dir) {
        Ok(repo) => repo,
        Err(err) => return json_err("StoreError", err),
    };
    match repo.remove_plan_guarded(&uid, &pid) {
        Ok(removed) => json_ok(&json!({ "removed": removed })),
        Err(RemoveError::ProtectedStatus) => json_err(
            "ProtectedStatus",
            "Cannot remove an active, proposed, or overdue flight plan from the list.",
        ),
        Err(RemoveError::Storage(err)) => json_err("StoreError", err),
    }
}
