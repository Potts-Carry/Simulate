//! Thin C-ABI entry points exposing zero-alloc `CockpitFeed` encoding, decoding, and status.

use core::ffi::{CStr, c_char};
use core::slice;

use super::FlightDeckByteBuffer;
use flightdeck_core::FlightDeckSession;
use flightdeck_link::cockpit_feed::{COCKPIT_FEED_KEY_LEN, STATE_FRAME_LEN, uid_hash_hex};

unsafe fn read_cstr<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr) }.to_str().ok()
}

/// Configures `CockpitFeed` sender ID, account ID (auto-deriving key from loaded SMK), and flag.
///
/// # Safety
///
/// `session` and `user_id_utf8` must be valid pointers (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_cockpit_feed_configure(
    session: *mut FlightDeckSession,
    sender_id: u64,
    user_id_utf8: *const c_char,
    enabled: bool,
) -> bool {
    let Some(sess) = (unsafe { session.as_mut() }) else {
        return false;
    };
    let uid = unsafe { read_cstr(user_id_utf8) }.unwrap_or("");
    sess.configure_cockpit_feed(sender_id, uid, enabled);
    true
}

/// Sets the random per-launch 32-bit `nonce_epoch` preventing ChaCha20 nonce reuse after restart.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_cockpit_feed_set_nonce_epoch(
    session: *mut FlightDeckSession,
    epoch: u32,
) {
    if let Some(sess) = unsafe { session.as_mut() } {
        sess.set_cockpit_feed_nonce_epoch(epoch);
    }
}

/// Installs an explicit 32-byte `CockpitFeed` session key (offline borrowing or tests).
///
/// # Safety
///
/// `session` must be valid (or null); `key_ptr` must reference `key_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_cockpit_feed_set_key(
    session: *mut FlightDeckSession,
    key_ptr: *const u8,
    key_len: usize,
) -> bool {
    let Some(sess) = (unsafe { session.as_mut() }) else {
        return false;
    };
    if key_ptr.is_null() || key_len != COCKPIT_FEED_KEY_LEN {
        return false;
    }
    let slice = unsafe { slice::from_raw_parts(key_ptr, key_len) };
    let Ok(bytes): Result<[u8; COCKPIT_FEED_KEY_LEN], _> = slice.try_into() else {
        return false;
    };
    sess.set_cockpit_feed_key(bytes);
    true
}

/// Clears any explicit 32-byte session feed key (falling back to SMK-derived key if loaded).
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_cockpit_feed_clear_key(
    session: *mut FlightDeckSession,
) {
    if let Some(sess) = unsafe { session.as_mut() } {
        sess.clear_cockpit_feed_key();
    }
}

/// Records the monotonic microsecond timestamp when raw Connext/GDL-90 bytes arrived.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_cockpit_feed_note_panel_rx(
    session: *mut FlightDeckSession,
    now_mono_us: u64,
) {
    if let Some(sess) = unsafe { session.as_mut() } {
        sess.note_cockpit_panel_rx_mono_us(now_mono_us);
    }
}

/// Records the receiver monotonic microsecond timestamp for the current render tick.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_cockpit_feed_set_render_mono_us(
    session: *mut FlightDeckSession,
    now_mono_us: u64,
) {
    if let Some(sess) = unsafe { session.as_mut() } {
        sess.set_cockpit_feed_render_mono_us(now_mono_us);
    }
}

/// Encodes and encrypts one 128-byte `AttitudeNavState` frame directly into `out_buf` (zero alloc).
/// Returns `128` on success or `0` if unavailable / buffer too small.
///
/// # Safety
///
/// `session` must be valid (or null); `out_buf` must be writable for `out_cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_cockpit_feed_encode_state(
    session: *mut FlightDeckSession,
    now_mono_us: u64,
    out_buf: *mut u8,
    out_cap: usize,
) -> usize {
    let Some(sess) = (unsafe { session.as_mut() }) else {
        return 0;
    };
    if out_buf.is_null() || out_cap < STATE_FRAME_LEN {
        return 0;
    }
    let mut stack_buf = [0_u8; STATE_FRAME_LEN];
    let Some(len) = sess.encode_cockpit_feed_state(now_mono_us, &mut stack_buf) else {
        return 0;
    };
    let dst = unsafe { slice::from_raw_parts_mut(out_buf, len) };
    if let Some(src) = stack_buf.get(..len) {
        dst.copy_from_slice(src);
        len
    } else {
        0
    }
}

/// Encodes and encrypts a throttled (`<= 2 Hz`) `TrafficBatch` UDP datagram.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_cockpit_feed_encode_traffic(
    session: *mut FlightDeckSession,
    now_mono_us: u64,
) -> FlightDeckByteBuffer {
    let Some(sess) = (unsafe { session.as_mut() }) else {
        return FlightDeckByteBuffer::empty();
    };
    match sess.encode_cockpit_feed_traffic(now_mono_us) {
        Some(bytes) => FlightDeckByteBuffer::from_vec(bytes),
        None => FlightDeckByteBuffer::empty(),
    }
}

/// Authenticates, replay-checks, arbitrates, and ingests one incoming `CockpitFeed` UDP datagram.
/// Returns `1` (state), `2` (traffic), or `0` (dropped/rejected).
///
/// # Safety
///
/// `session` must be valid (or null); `data_ptr` must reference `data_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_cockpit_feed_ingest_datagram(
    session: *mut FlightDeckSession,
    data_ptr: *const u8,
    data_len: usize,
    now_mono_us: u64,
    now_ms: u64,
) -> u8 {
    let Some(sess) = (unsafe { session.as_mut() }) else {
        return 0;
    };
    if data_ptr.is_null() || data_len == 0 {
        return 0;
    }
    let slice = unsafe { slice::from_raw_parts(data_ptr, data_len) };
    sess.ingest_cockpit_feed_datagram(slice, now_mono_us, now_ms)
}

/// Returns compact UTF-8 JSON status summary for `CockpitFeed` UI badges.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_cockpit_feed_status_json(
    session: *const FlightDeckSession,
    now_ms: u64,
) -> FlightDeckByteBuffer {
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return FlightDeckByteBuffer::empty();
    };
    FlightDeckByteBuffer::from_vec(sess.cockpit_feed_status_json(now_ms).into_bytes())
}

/// Enables or disables suppressing high-latency Internet ADS-B targets in conformal XR frames.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_set_suppress_internet_adsb_in_xr(
    session: *mut FlightDeckSession,
    suppress: bool,
) {
    if let Some(sess) = unsafe { session.as_mut() } {
        sess.set_suppress_internet_adsb_in_xr(suppress);
    }
}

/// Computes the 8-char lowercase hex Bonjour `uid_hash` for `user_id_utf8` (zero PII).
///
/// # Safety
///
/// `user_id_utf8` must be a valid NUL-terminated UTF-8 string (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_cockpit_feed_uid_hash_hex(
    user_id_utf8: *const c_char,
) -> FlightDeckByteBuffer {
    let Some(uid) = (unsafe { read_cstr(user_id_utf8) }) else {
        return FlightDeckByteBuffer::empty();
    };
    if uid.is_empty() {
        return FlightDeckByteBuffer::empty();
    }
    FlightDeckByteBuffer::from_vec(uid_hash_hex(uid).into_bytes())
}
