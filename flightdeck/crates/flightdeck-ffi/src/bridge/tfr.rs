//! Cache and render the FAA graphic feed without a route or a live simulator session.

use super::{FlightDeckByteBuffer, fpl::read_str};
use core::ffi::c_char;
use flightdeck_map::airspace::{
    style::graphic_tfr_layers,
    tfr::{TfrCatalog, TfrOverlay, TfrRequest},
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
struct Snapshot {
    catalog: String,
    requests: Vec<TfrRequest>,
    overlay: TfrOverlay,
}

fn encode(value: &impl Serialize) -> FlightDeckByteBuffer {
    serde_json::to_vec(value).map_or_else(
        |_| FlightDeckByteBuffer::empty(),
        FlightDeckByteBuffer::from_vec,
    )
}

/// Builds map and synthetic-vision layers for the FAA TFR source.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_graphic_tfr_layers_json() -> FlightDeckByteBuffer {
    encode(&graphic_tfr_layers("graphic_tfr"))
}

/// Reconcile a new FAA list, accept a batch of XML details or re-evaluate a cached schedule.
///
/// # Safety
///
/// Each string is null or a NUL-terminated UTF-8 string valid for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_graphic_tfr_json(
    cache: *const c_char,
    index: *const c_char,
    details: *const c_char,
    checked_at: i64,
    reference_utc: i64,
    stale: bool,
) -> FlightDeckByteBuffer {
    // SAFETY: The caller keeps all three string buffers alive through this call.
    let (cache, index, details) = unsafe { (read_str(cache), read_str(index), read_str(details)) };
    let mut catalog: TfrCatalog = cache
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    if let Some(list) = index {
        let Ok(updated) = catalog.reconcile(list, checked_at) else {
            return FlightDeckByteBuffer::empty();
        };
        catalog = updated;
    }
    if catalog.checked_at() <= 0 {
        return FlightDeckByteBuffer::empty();
    }
    if let Some(batch) = details {
        let Ok(documents) = serde_json::from_str::<BTreeMap<String, String>>(batch) else {
            return FlightDeckByteBuffer::empty();
        };
        for (id, xml) in documents {
            catalog.supply(&id, &xml);
        }
    }
    let Ok(serialized) = serde_json::to_string(&catalog) else {
        return FlightDeckByteBuffer::empty();
    };
    encode(&Snapshot {
        catalog: serialized,
        requests: catalog.pending(),
        overlay: catalog.overlay(reference_utc, stale),
    })
}

/// Return FAA notices at a held map coordinate in the same format as NASR hits.
///
/// # Safety
///
/// `cache` must be null or a NUL-terminated UTF-8 string valid for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_graphic_tfr_hits_json(
    cache: *const c_char,
    reference_utc: i64,
    stale: bool,
    latitude: f64,
    longitude: f64,
) -> FlightDeckByteBuffer {
    // SAFETY: The cache is borrowed only for this call.
    let Some(catalog) =
        unsafe { read_str(cache) }.and_then(|s| serde_json::from_str::<TfrCatalog>(s).ok())
    else {
        return FlightDeckByteBuffer::empty();
    };
    encode(&catalog.hits_at(reference_utc, stale, latitude, longitude))
}
