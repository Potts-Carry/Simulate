//! FIS-B reception snapshots on demand and lightweight map invalidation.
use super::FlightDeckByteBuffer;
use flightdeck_core::FlightDeckSession;

/// Session-local receiver restriction revision.
///
/// # Safety
/// Pass null or a session valid for a shared borrow during this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_fisb_revision(
    session: *const FlightDeckSession,
) -> u64 {
    // SAFETY: Session access is serialized by the host.
    unsafe { session.as_ref() }.map_or(0, FlightDeckSession::fisb_revision)
}

/// Products, ages, diagnostics and notices for the Receivers page.
///
/// # Safety
/// Pass null or a session valid for a shared borrow during this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_fisb_status_json(
    session: *const FlightDeckSession,
    now_utc_s: i64,
) -> FlightDeckByteBuffer {
    // SAFETY: Session access is serialized by the host.
    let Some(s) = (unsafe { session.as_ref() }) else {
        return FlightDeckByteBuffer::empty();
    };
    serde_json::to_vec(&s.fisb_status(now_utc_s)).map_or_else(
        |_| FlightDeckByteBuffer::empty(),
        FlightDeckByteBuffer::from_vec,
    )
}
