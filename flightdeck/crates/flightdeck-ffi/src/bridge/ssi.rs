//! Thin C-ABI entry points exposing pure-Rust `SSI` (`FloatingGlobe <-> VrPlanning`) intents,
//! animation stepping, and JSON render frames.

use core::ffi::{CStr, c_char};

use super::FlightDeckByteBuffer;
use flightdeck_core::FlightDeckSession;

/// Applies a UTF-8 JSON [`flightdeck_core::SsiIntent`] to `session`'s `SSI` state.
///
/// Returns `true` when the intent decoded and applied cleanly, or `false` on null/invalid input.
///
/// # Safety
///
/// `session` and `intent_json_utf8` must be valid pointers (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_ssi_apply_intent_json(
    session: *mut FlightDeckSession,
    intent_json_utf8: *const c_char,
) -> bool {
    let Some(sess) = (unsafe { session.as_mut() }) else {
        return false;
    };
    if intent_json_utf8.is_null() {
        return false;
    }
    let Ok(json) = (unsafe { CStr::from_ptr(intent_json_utf8) }).to_str() else {
        return false;
    };
    sess.ssi_apply_intent_json(json)
}

/// Advances `session`'s `FloatingGlobe <-> VrPlanning` animation by `dt_s` seconds.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_ssi_step(session: *mut FlightDeckSession, dt_s: f32) {
    if let Some(sess) = unsafe { session.as_mut() } {
        sess.ssi_step(dt_s);
    }
}

/// Builds and serializes the current [`flightdeck_core::SsiRenderFrame`] as UTF-8 JSON.
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_ssi_frame_json(
    session: *mut FlightDeckSession,
    now_ms: u64,
) -> FlightDeckByteBuffer {
    let Some(sess) = (unsafe { session.as_mut() }) else {
        return FlightDeckByteBuffer::empty();
    };
    FlightDeckByteBuffer::from_vec(sess.ssi_frame_json(now_ms).into_bytes())
}

/// Serializes centralized [`flightdeck_core::HwdCockpitConfig`] defaults as UTF-8 JSON.
///
/// # Safety
///
/// `session` must be valid (or null; returns default config JSON when valid).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_hwd_config_json(
    session: *const FlightDeckSession,
) -> FlightDeckByteBuffer {
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return FlightDeckByteBuffer::empty();
    };
    FlightDeckByteBuffer::from_vec(sess.hwd_config_json().into_bytes())
}

/// Serializes the current soft air-wall MapLibre shader global-state JSON (`"null"` if unavailable).
///
/// # Safety
///
/// `session` must be valid (or null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_airspace_barrier_json(
    session: *const FlightDeckSession,
) -> FlightDeckByteBuffer {
    let Some(sess) = (unsafe { session.as_ref() }) else {
        return FlightDeckByteBuffer::empty();
    };
    FlightDeckByteBuffer::from_vec(sess.airspace_barrier_json().into_bytes())
}
