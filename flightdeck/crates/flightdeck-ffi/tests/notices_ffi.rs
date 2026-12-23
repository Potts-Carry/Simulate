//! Integration tests for stateful `NotamCoordinator` and `CacheStore` C-ABI entry points.

use core::ffi::c_void;
use core::slice;
use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_byte_buffer_free, flightdeck_session_free,
    flightdeck_session_new_on, flightdeck_session_notices_advance_time_json,
    flightdeck_session_notices_facility_json, flightdeck_session_notices_ingest_nms_error,
    flightdeck_session_notices_ingest_nms_json, flightdeck_session_notices_ingest_tfr_details_json,
    flightdeck_session_notices_ingest_tfr_index_json, flightdeck_session_notices_plan_sync_json,
    flightdeck_session_notices_status_json, flightdeck_session_notices_tfr_overlay_json,
    flightdeck_session_notices_update_context_json, flightdeck_session_open_cache_store,
};
use serde_json::{Value, json};
use std::ffi::CString;

const CAPE_XML: &str = include_str!("../../flightdeck-map/src/airspace/tfr/tests/cape.xml");
const CAPE_START: i64 = 1_797_670_140;

unsafe fn take_utf8_and_free(buf: FlightDeckByteBuffer) -> String {
    if buf.ptr.is_null() || buf.len == 0 {
        return String::new();
    }
    let bytes = unsafe { slice::from_raw_parts(buf.ptr, buf.len) }.to_vec();
    unsafe { flightdeck_byte_buffer_free(buf) };
    String::from_utf8(bytes).unwrap_or_default()
}

unsafe fn populate_session_notices(sess: *mut c_void, c_path: &CString) {
    let sess = sess.cast();
    assert!(unsafe {
        flightdeck_session_open_cache_store(sess, c_path.as_ptr(), CAPE_START, 1_000)
    });
    let ctx = CString::new(
        json!({
            "authenticated": true,
            "online": true,
            "tfrEnabled": true,
            "notamsEnabled": true,
            "inspectedFacility": "KEWR"
        })
        .to_string(),
    )
    .unwrap();
    assert!(unsafe { flightdeck_session_notices_update_context_json(sess, ctx.as_ptr()) });
    let actions_str =
        unsafe { take_utf8_and_free(flightdeck_session_notices_plan_sync_json(sess, CAPE_START)) };
    let actions: Value = serde_json::from_str(&actions_str).unwrap();
    assert!(!actions.as_array().unwrap().is_empty());

    let idx = CString::new(
        json!([{"notam_id": "6/3491", "facility": "ZMA", "type": "SPACE OPERATIONS", "mod_abs_time": "202612160158"}])
            .to_string(),
    )
    .unwrap();
    let idx_delta = unsafe {
        take_utf8_and_free(flightdeck_session_notices_ingest_tfr_index_json(
            sess,
            idx.as_ptr(),
            CAPE_START,
        ))
    };
    assert_eq!(
        serde_json::from_str::<Value>(&idx_delta).unwrap()["ingested"],
        1
    );

    let details = CString::new(json!({ "6/3491": CAPE_XML }).to_string()).unwrap();
    let det_delta = unsafe {
        take_utf8_and_free(flightdeck_session_notices_ingest_tfr_details_json(
            sess,
            details.as_ptr(),
            CAPE_START,
        ))
    };
    assert_eq!(
        serde_json::from_str::<Value>(&det_delta).unwrap()["ingested"],
        1
    );

    let src = CString::new("faa_nms").unwrap();
    let scope = CString::new("facility:KEWR").unwrap();
    let etag = CString::new("W/\"kewr1\"").unwrap();
    let env = CString::new(ewr_envelope_json()).unwrap();
    unsafe {
        take_utf8_and_free(flightdeck_session_notices_ingest_nms_json(
            sess,
            src.as_ptr(),
            scope.as_ptr(),
            env.as_ptr(),
            etag.as_ptr(),
            CAPE_START + 60,
        ));
    }
}

fn ewr_envelope_json() -> String {
    json!({
        "as_of_utc": "2026-12-19T08:50:00Z",
        "cursor_utc": "2026-12-19T08:50:00Z",
        "delta": false,
        "stale": false,
        "cache_age_s": 0,
        "source": "faa_nms",
        "sources": ["faa_nms"],
        "coverage": "complete",
        "upstream_status": "ok",
        "items": [{
            "nms_id": "NMS_EWR_1",
            "notam_id": "!EWR 12/045",
            "accountability": "EWR",
            "location": "EWR",
            "icao_location": "KEWR",
            "classification": "DOM",
            "keyword": "RWY",
            "severity": "warning",
            "effective_start_utc": "2026-12-19T08:00:00Z",
            "effective_end_utc": "2026-12-19T14:00:00Z",
            "text": "RWY 04L/22R CLSD",
            "raw_text": "!EWR 12/045 RWY 04L/22R CLSD",
            "last_updated_utc": "2026-12-19T08:50:00Z"
        }],
        "tombstones": []
    })
    .to_string()
}

unsafe fn verify_reopened_session(sess2: *mut c_void, c_path: &CString) {
    let sess2 = sess2.cast();
    assert!(unsafe {
        flightdeck_session_open_cache_store(sess2, c_path.as_ptr(), CAPE_START + 90, 91_000)
    });
    let st_str = unsafe {
        take_utf8_and_free(flightdeck_session_notices_status_json(
            sess2,
            CAPE_START + 90,
        ))
    };
    let st: Value = serde_json::from_str(&st_str).unwrap();
    assert_eq!(st["tfrCount"], 1);
    assert_eq!(st["fusedCount"], 1);

    let overlay_str = unsafe {
        take_utf8_and_free(flightdeck_session_notices_tfr_overlay_json(
            sess2,
            CAPE_START + 90,
        ))
    };
    assert_eq!(
        serde_json::from_str::<Value>(&overlay_str).unwrap()["mapped_ids"][0],
        "6/3491"
    );

    let src = CString::new("faa_nms").unwrap();
    let scope = CString::new("facility:KEWR").unwrap();
    let kewr_code = CString::new("KEWR").unwrap();
    let err_reason = CString::new("upstream_unavailable").unwrap();
    unsafe {
        flightdeck_session_notices_ingest_nms_error(
            sess2,
            src.as_ptr(),
            scope.as_ptr(),
            503,
            false,
            0,
            err_reason.as_ptr(),
            CAPE_START + 100,
        );
    }
    let ewr_str = unsafe {
        take_utf8_and_free(flightdeck_session_notices_facility_json(
            sess2,
            kewr_code.as_ptr(),
            CAPE_START + 110,
        ))
    };
    let ewr: Value = serde_json::from_str(&ewr_str).unwrap();
    assert_eq!(ewr["stale"], true);
    assert_eq!(ewr["items"].as_array().unwrap().len(), 1);
    unsafe {
        take_utf8_and_free(flightdeck_session_notices_advance_time_json(
            sess2,
            CAPE_START + 120,
        ));
    }
}

#[test]
fn ffi_session_notices_lifecycle_persists_in_redb_and_survives_reopen() {
    let db_path = std::env::temp_dir().join(format!(
        "flightdeck_ffi_notices_{}.redb",
        std::process::id()
    ));
    std::fs::remove_file(&db_path).ok();
    let c_path = CString::new(db_path.to_str().unwrap()).unwrap();

    unsafe {
        let sess = flightdeck_session_new_on(0);
        assert!(!sess.is_null());
        populate_session_notices(sess.cast(), &c_path);
        flightdeck_session_free(sess);

        let sess2 = flightdeck_session_new_on(0);
        verify_reopened_session(sess2.cast(), &c_path);
        flightdeck_session_free(sess2);
    }

    std::fs::remove_file(&db_path).ok();
}
