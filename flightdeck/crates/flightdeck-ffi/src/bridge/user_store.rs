//! C-ABI entry points for opening `Application Support/flightdeck-user.redb` and accessing
//! non-CRDT `local_only_state` (FlightStore, local pack manifest metadata, ATC filing isolation).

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

/// Opens `Application Support/flightdeck-user.redb` at `path` and restores persisted `FlightStore`.
///
/// # Safety
///
/// `session` and `path` must be valid pointers (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_open_user_store(
    session: *mut FlightDeckSession,
    path: *const c_char,
) -> bool {
    let (Some(sess), Some(path_s)) = (unsafe { session.as_mut() }, unsafe { read_cstr(path) })
    else {
        return false;
    };
    sess.open_user_store(path_s).is_ok()
}

/// Reads an entry from non-CRDT `local_only_state` in `UserStore`.
///
/// # Safety
///
/// `session`, `namespace_utf8`, and `key_utf8` must be valid pointers (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_user_local_state_get(
    session: *const FlightDeckSession,
    namespace_utf8: *const c_char,
    key_utf8: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(sess), Some(ns), Some(key)) = (
        unsafe { session.as_ref() },
        unsafe { read_cstr(namespace_utf8) },
        unsafe { read_cstr(key_utf8) },
    ) else {
        return FlightDeckByteBuffer::empty();
    };
    match sess.user_local_state_get(ns, key) {
        Some(bytes) => FlightDeckByteBuffer::from_vec(bytes),
        None => FlightDeckByteBuffer::empty(),
    }
}

/// Writes an entry into non-CRDT `local_only_state` in `UserStore`.
///
/// # Safety
///
/// `session`, `namespace_utf8`, `key_utf8`, and `data` must be valid pointers for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_user_local_state_put(
    session: *const FlightDeckSession,
    namespace_utf8: *const c_char,
    key_utf8: *const c_char,
    data: *const u8,
    len: usize,
) -> bool {
    let (Some(sess), Some(ns), Some(key)) = (
        unsafe { session.as_ref() },
        unsafe { read_cstr(namespace_utf8) },
        unsafe { read_cstr(key_utf8) },
    ) else {
        return false;
    };
    let payload = if data.is_null() || len == 0 {
        Vec::new()
    } else {
        unsafe { slice::from_raw_parts(data, len) }.to_vec()
    };
    sess.user_local_state_put(ns, key, payload).is_ok()
}

/// Builds a Loro CRDT [`flightdeck_store::SyncPushRequest`] JSON payload for `(user_id, doc_id)`.
///
/// # Safety
///
/// `session`, `user_id_utf8`, and `doc_id_utf8` must be valid pointers (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_sync_build_push_json(
    session: *const FlightDeckSession,
    user_id_utf8: *const c_char,
    doc_id_utf8: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(sess), Some(uid), Some(doc_id)) = (
        unsafe { session.as_ref() },
        unsafe { read_cstr(user_id_utf8) },
        unsafe { read_cstr(doc_id_utf8) },
    ) else {
        return FlightDeckByteBuffer::empty();
    };
    match sess.sync_build_push_json(uid, doc_id) {
        Ok(json) => FlightDeckByteBuffer::from_vec(json.into_bytes()),
        Err(_) => FlightDeckByteBuffer::empty(),
    }
}

/// Applies a Loro CRDT [`flightdeck_store::SyncPullResponse`] JSON payload into `UserStore`,
/// returning the merged document JSON.
///
/// # Safety
///
/// `session`, `user_id_utf8`, and `pull_json_utf8` must be valid pointers (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_sync_apply_pull_json(
    session: *const FlightDeckSession,
    user_id_utf8: *const c_char,
    pull_json_utf8: *const c_char,
) -> FlightDeckByteBuffer {
    let (Some(sess), Some(uid), Some(pull_json)) = (
        unsafe { session.as_ref() },
        unsafe { read_cstr(user_id_utf8) },
        unsafe { read_cstr(pull_json_utf8) },
    ) else {
        return FlightDeckByteBuffer::empty();
    };
    match sess.sync_apply_pull_json(uid, pull_json) {
        Ok(json) => FlightDeckByteBuffer::from_vec(json.into_bytes()),
        Err(_) => FlightDeckByteBuffer::empty(),
    }
}
