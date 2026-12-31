//! Local altimeter actions and the last HUD frame's typed decision.
use super::{FlightDeckByteBuffer, FlightDeckSession};
use flightdeck_ownship::altimetry::Dial;

/// Apply a pilot selection (1 hundredths inHg, 2 whole hPa, 3 STD, 4/5 relative steps, 6 clear).
///
/// # Safety
/// The session must be null or live and exclusively borrowed for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_dial_altimeter(
    session: *mut FlightDeckSession,
    unit: u8,
    value: i32,
) -> bool {
    let dial = match unit {
        1 | 2 => {
            let Ok(v) = u16::try_from(value) else {
                return false;
            };
            if unit == 1 {
                Dial::InHg(v)
            } else {
                Dial::Hpa(v)
            }
        }
        4 if value != 0 => Dial::StepInHg(value),
        5 if value != 0 => Dial::StepHpa(value),
        3 if value == 0 => Dial::Std,
        6 if value == 0 => Dial::Clear,
        _ => return false,
    };
    // SAFETY: Caller guarantees exclusive access to a live session or null.
    unsafe { session.as_mut() }.is_some_and(|s| s.dial_altimeter(dial))
}

/// Return the altimetry object from receiver status without a second frame or a full receiver poll.
///
/// # Safety
/// The session must be null or readable. Free the returned buffer once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_altimetry_json(
    session: *const FlightDeckSession,
) -> FlightDeckByteBuffer {
    // SAFETY: Caller guarantees shared access to a live session or null.
    let Some(s) = (unsafe { session.as_ref() }) else {
        return FlightDeckByteBuffer::empty();
    };
    FlightDeckByteBuffer::from_vec(serde_json::to_vec(&s.altimetry()).unwrap_or_default())
}

/// Revision of the current tape, so unchanging frames need no JSON work.
///
/// # Safety
/// The session must be null or readable for the duration of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_session_altimetry_revision(
    session: *const FlightDeckSession,
) -> u64 {
    // SAFETY: Caller guarantees shared access to a live session or null.
    unsafe { session.as_ref() }.map_or(0, FlightDeckSession::altimetry_revision)
}
