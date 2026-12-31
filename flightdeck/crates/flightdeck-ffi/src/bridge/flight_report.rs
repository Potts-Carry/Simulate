//! Staging-only offline flight test bridge.
use super::FlightDeckByteBuffer;
use core::ffi::c_char;

/// Returns a JSON assessment of a synchronized recording, or an empty
/// buffer for a production build or an unreadable recording.
///
/// # Safety
/// The input must be null or a live NUL-terminated UTF-8 path.
/// The caller releases the result using `flightdeck_byte_buffer_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_flight_report_json(
    path: *const c_char,
) -> FlightDeckByteBuffer {
    #[cfg(feature = "staging-env")]
    {
        // SAFETY: The caller provides a readable path for this call.
        let path = unsafe { super::fpl::read_str(path) };
        path.and_then(|p| flightdeck_flighttest::checkpoint(std::path::Path::new(p)).ok())
            .and_then(|report| serde_json::to_vec(&report).ok())
            .map_or_else(FlightDeckByteBuffer::empty, FlightDeckByteBuffer::from_vec)
    }
    #[cfg(not(feature = "staging-env"))]
    {
        let _path = path;
        FlightDeckByteBuffer::empty()
    }
}

// The staging app has a single active report. Reserve a generation before
// dispatch so even work queued at takeoff is cancelled before reading files.
use std::sync::atomic::{AtomicU64, Ordering};
static REPORT: AtomicU64 = AtomicU64::new(0);

/// Reserve a new report generation, superseding any previous report.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_flight_report_begin() -> u64 {
    if !cfg!(feature = "staging-env") {
        return 0;
    }
    REPORT.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
}

/// Invalidate a queued or running generation without affecting a later report.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_flight_report_cancel(token: u64) {
    if !cfg!(feature = "staging-env") {
        return;
    }
    let _ = REPORT.compare_exchange(
        token,
        token.wrapping_add(1),
        Ordering::AcqRel,
        Ordering::Acquire,
    );
}

/// Evaluate a JSON array of local paths. Only the first may be a live writer.
/// Returns an empty buffer on cancellation, error or in production.
///
/// # Safety
/// The request must be null or a live NUL-terminated UTF-8 string.
/// Release the result with `flightdeck_byte_buffer_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_flight_reports_json(
    request: *const c_char,
    active: bool,
    token: u64,
) -> FlightDeckByteBuffer {
    #[cfg(feature = "staging-env")]
    {
        let cancelled = || REPORT.load(Ordering::Acquire) != token;
        // SAFETY: The caller guarantees the request lives through this call.
        let json = unsafe { super::fpl::read_str(request) };
        json.and_then(|s| serde_json::from_str::<Vec<std::path::PathBuf>>(s).ok())
            .filter(|v| (!active || !v.is_empty()) && !cancelled())
            .and_then(|paths| {
                let paths = paths.iter().map(|p| p.as_path()).collect::<Vec<_>>();
                flightdeck_flighttest::recordings(&paths, active, cancelled).ok()
            })
            .filter(|_| !cancelled())
            .and_then(|report| serde_json::to_vec(&report).ok())
            .map_or_else(FlightDeckByteBuffer::empty, FlightDeckByteBuffer::from_vec)
    }
    #[cfg(not(feature = "staging-env"))]
    {
        let _ = (request, active, token);
        FlightDeckByteBuffer::empty()
    }
}
