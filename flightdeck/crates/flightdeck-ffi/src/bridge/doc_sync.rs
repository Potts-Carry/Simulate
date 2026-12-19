//! C-ABI entry points for E2EE `doc-sync` (`DocSyncPlanner` + `XChaCha20-Poly1305` + Loro).

use core::ffi::{CStr, c_char};
use core::slice;

use super::FlightDeckByteBuffer;
use flightdeck_core::FlightDeckSession;

unsafe fn read_cstr<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr) }.to_str().ok()
}

/// Installs the 32-byte Sync Master Key (SMK) in volatile session memory (never persisted to `redb`).
///
/// # Safety
///
/// `session` must be valid (or null), and `key_ptr` must point to `key_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_doc_sync_set_key(
    session: *mut FlightDeckSession,
    key_ptr: *const u8,
    key_len: usize,
) -> bool {
    let Some(sess) = (unsafe { session.as_mut() }) else {
        return false;
    };
    if key_ptr.is_null() || key_len != 32 {
        return false;
    }
    let slice = unsafe { slice::from_raw_parts(key_ptr, key_len) };
    let Ok(bytes): Result<[u8; 32], _> = slice.try_into() else {
        return false;
    };
    sess.set_doc_sync_master_key(bytes);
    true
}

/// Drops and zeroizes the active SMK from session memory, re-arming bootstrap probing.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_doc_sync_clear_key(session: *mut FlightDeckSession) {
    if let Some(sess) = unsafe { session.as_mut() } {
        sess.clear_doc_sync_master_key();
    }
}

/// Marks `doc_id_utf8` locally modified at `now_utc_s` (debounced by `DocSyncPlanner`).
///
/// # Safety
///
/// `session` and `doc_id_utf8` must be valid pointers (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_doc_sync_mark_dirty(
    session: *mut FlightDeckSession,
    doc_id_utf8: *const c_char,
    now_utc_s: i64,
) {
    let (Some(sess), Some(doc_id)) = (unsafe { session.as_mut() }, unsafe {
        read_cstr(doc_id_utf8)
    }) else {
        return;
    };
    sess.mark_doc_sync_dirty(doc_id, now_utc_s);
}

/// Clears background pull cooldowns on app foregrounding or network recovery.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_doc_sync_notify_foreground(
    session: *mut FlightDeckSession,
) {
    if let Some(sess) = unsafe { session.as_mut() } {
        sess.notify_doc_sync_foreground();
    }
}

/// Plans the next batch of bootstrap-probe or encrypted sync actions as JSON.
///
/// # Safety
///
/// `session` and `user_id_utf8` must be valid pointers (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_doc_sync_plan_json(
    session: *mut FlightDeckSession,
    user_id_utf8: *const c_char,
    now_utc_s: i64,
    auth_ok: bool,
    online: bool,
) -> FlightDeckByteBuffer {
    let (Some(sess), Some(uid)) = (unsafe { session.as_mut() }, unsafe {
        read_cstr(user_id_utf8)
    }) else {
        return FlightDeckByteBuffer::empty();
    };
    FlightDeckByteBuffer::from_vec(
        sess.plan_doc_sync_json(uid, now_utc_s, auth_ok, online)
            .into_bytes(),
    )
}

/// Builds the HTTP JSON body for `POST /v1/sync/docs/{doc_id}` (`mode`: `"probe"` or `"sync"`).
///
/// # Safety
///
/// All pointers must be valid NUL-terminated UTF-8 strings (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_doc_sync_build_push_json(
    session: *const FlightDeckSession,
    user_id_utf8: *const c_char,
    doc_id_utf8: *const c_char,
    mode_utf8: *const c_char,
    include_compact_snapshot: bool,
) -> FlightDeckByteBuffer {
    let (Some(sess), Some(uid), Some(doc_id), Some(mode)) = (
        unsafe { session.as_ref() },
        unsafe { read_cstr(user_id_utf8) },
        unsafe { read_cstr(doc_id_utf8) },
        unsafe { read_cstr(mode_utf8) },
    ) else {
        return FlightDeckByteBuffer::empty();
    };
    match sess.build_doc_sync_push_wire_json(uid, doc_id, mode, include_compact_snapshot) {
        Ok(json) => FlightDeckByteBuffer::from_vec(json.into_bytes()),
        Err(_) => FlightDeckByteBuffer::empty(),
    }
}

/// Feeds a raw HTTP response from `POST /v1/sync/docs/{doc_id}` back into Rust.
///
/// `retry_after_s < 0` means no `Retry-After` header was present.
///
/// # Safety
///
/// All pointers must be valid NUL-terminated UTF-8 strings (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_doc_sync_apply_response_json(
    session: *mut FlightDeckSession,
    user_id_utf8: *const c_char,
    doc_id_utf8: *const c_char,
    mode_utf8: *const c_char,
    http_status: u16,
    body_utf8: *const c_char,
    etag_utf8: *const c_char,
    retry_after_s: i64,
    now_utc_s: i64,
) -> FlightDeckByteBuffer {
    let (Some(sess), Some(uid), Some(doc_id), Some(mode)) = (
        unsafe { session.as_mut() },
        unsafe { read_cstr(user_id_utf8) },
        unsafe { read_cstr(doc_id_utf8) },
        unsafe { read_cstr(mode_utf8) },
    ) else {
        return FlightDeckByteBuffer::empty();
    };
    let body = unsafe { read_cstr(body_utf8) }.unwrap_or("");
    let etag = unsafe { read_cstr(etag_utf8) }.filter(|s| !s.is_empty());
    let retry_after = (retry_after_s >= 0).then(|| retry_after_s.unsigned_abs());
    match sess.apply_doc_sync_http_response_json(
        uid,
        doc_id,
        mode,
        http_status,
        body,
        etag,
        retry_after,
        now_utc_s,
    ) {
        Ok(json) => FlightDeckByteBuffer::from_vec(json.into_bytes()),
        Err(_) => FlightDeckByteBuffer::empty(),
    }
}

/// Returns compact JSON diagnostics describing the current E2EE `doc-sync` state.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_doc_sync_status_json(
    session: *const FlightDeckSession,
) -> FlightDeckByteBuffer {
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return FlightDeckByteBuffer::empty();
    };
    FlightDeckByteBuffer::from_vec(sess.doc_sync_status_json().into_bytes())
}

/// Writes the 32-byte WebAuthn PRF evaluation salt into `out_32_bytes`.
///
/// When `user_id_utf8` is null or empty, writes the deterministic application-wide salt
/// used during passkey assertion before `user_sub` is known.
///
/// # Safety
///
/// `user_id_utf8` may be null or a valid NUL-terminated UTF-8 string. `out_32_bytes` must
/// point to at least 32 writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_doc_sync_prf_salt(
    user_id_utf8: *const c_char,
    out_32_bytes: *mut u8,
) -> bool {
    if out_32_bytes.is_null() {
        return false;
    }
    let user_id = unsafe { read_cstr(user_id_utf8) }.unwrap_or("");
    let salt = if user_id.is_empty() {
        flightdeck_store::e2ee::global_prf_eval_salt()
    } else {
        flightdeck_store::e2ee::derive_prf_salt(user_id)
    };
    let out = unsafe { slice::from_raw_parts_mut(out_32_bytes, 32) };
    out.copy_from_slice(&salt);
    true
}

/// Wraps a 32-byte SMK using a 32-byte Passkey PRF secret, returning JSON `WrappedSmk`.
///
/// When `prf_salt_ptr` is null or `prf_salt_len != 32`, uses `derive_prf_salt(user_id)`.
///
/// # Safety
///
/// Pointer arguments must be valid for their declared lengths (or null for `prf_salt_ptr`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_doc_sync_wrap_smk_json(
    smk_ptr: *const u8,
    smk_len: usize,
    prf_secret_ptr: *const u8,
    prf_secret_len: usize,
    prf_salt_ptr: *const u8,
    prf_salt_len: usize,
    user_id_utf8: *const c_char,
    credential_id_utf8: *const c_char,
) -> FlightDeckByteBuffer {
    if smk_ptr.is_null() || prf_secret_ptr.is_null() || smk_len != 32 || prf_secret_len != 32 {
        return FlightDeckByteBuffer::empty();
    }
    let (Some(uid), Some(cred_id)) = (unsafe { read_cstr(user_id_utf8) }, unsafe {
        read_cstr(credential_id_utf8)
    }) else {
        return FlightDeckByteBuffer::empty();
    };
    let Ok(smk): Result<[u8; 32], _> = (unsafe { slice::from_raw_parts(smk_ptr, 32) }).try_into()
    else {
        return FlightDeckByteBuffer::empty();
    };
    let Ok(prf_secret): Result<[u8; 32], _> =
        (unsafe { slice::from_raw_parts(prf_secret_ptr, 32) }).try_into()
    else {
        return FlightDeckByteBuffer::empty();
    };
    let wrapped = if !prf_salt_ptr.is_null() && prf_salt_len == 32 {
        let Ok(salt): Result<[u8; 32], _> =
            (unsafe { slice::from_raw_parts(prf_salt_ptr, 32) }).try_into()
        else {
            return FlightDeckByteBuffer::empty();
        };
        flightdeck_store::e2ee::wrap_smk_with_prf_salt(&smk, &prf_secret, &salt, uid, cred_id)
    } else {
        flightdeck_store::e2ee::wrap_smk_with_prf(&smk, &prf_secret, uid, cred_id)
    };
    match wrapped.and_then(|w| {
        serde_json::to_vec(&w).map_err(|e| flightdeck_store::StoreError::Encode(e.to_string()))
    }) {
        Ok(bytes) => FlightDeckByteBuffer::from_vec(bytes),
        Err(_) => FlightDeckByteBuffer::empty(),
    }
}

/// Unwraps a Base64-encoded PRF-wrapped SMK into `out_32_bytes`, verifying AAD & `expected_key_id`.
///
/// # Safety
///
/// All string pointers must be valid NUL-terminated UTF-8 strings; `prf_secret_ptr` must point
/// to `prf_secret_len` readable bytes; `out_32_bytes` must point to 32 writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_doc_sync_unwrap_smk(
    wrapped_smk_b64_utf8: *const c_char,
    prf_secret_ptr: *const u8,
    prf_secret_len: usize,
    user_id_utf8: *const c_char,
    credential_id_utf8: *const c_char,
    expected_key_id_utf8: *const c_char,
    out_32_bytes: *mut u8,
) -> bool {
    if prf_secret_ptr.is_null() || prf_secret_len != 32 || out_32_bytes.is_null() {
        return false;
    }
    let (Some(b64), Some(uid), Some(cred_id), Some(expected_id)) = (
        unsafe { read_cstr(wrapped_smk_b64_utf8) },
        unsafe { read_cstr(user_id_utf8) },
        unsafe { read_cstr(credential_id_utf8) },
        unsafe { read_cstr(expected_key_id_utf8) },
    ) else {
        return false;
    };
    let Ok(prf_secret): Result<[u8; 32], _> =
        (unsafe { slice::from_raw_parts(prf_secret_ptr, 32) }).try_into()
    else {
        return false;
    };
    let Ok(smk) =
        flightdeck_store::e2ee::unwrap_smk_with_prf(b64, &prf_secret, uid, cred_id, expected_id)
    else {
        return false;
    };
    let out = unsafe { slice::from_raw_parts_mut(out_32_bytes, 32) };
    out.copy_from_slice(&smk);
    true
}
