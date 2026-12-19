#![allow(missing_docs)]

use std::ffi::CString;

use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_byte_buffer_free, flightdeck_doc_sync_prf_salt,
    flightdeck_doc_sync_unwrap_smk, flightdeck_doc_sync_wrap_smk_json,
    flightdeck_session_doc_sync_apply_response_json, flightdeck_session_doc_sync_build_push_json,
    flightdeck_session_doc_sync_clear_key, flightdeck_session_doc_sync_mark_dirty,
    flightdeck_session_doc_sync_notify_foreground, flightdeck_session_doc_sync_plan_json,
    flightdeck_session_doc_sync_set_key, flightdeck_session_doc_sync_status_json,
    flightdeck_session_free, flightdeck_session_new_on, flightdeck_session_open_user_store,
};
use serde_json::Value;

type R = Result<(), Box<dyn std::error::Error>>;

unsafe fn take_utf8(buf: FlightDeckByteBuffer) -> String {
    if buf.ptr.is_null() || buf.len == 0 {
        unsafe {
            flightdeck_byte_buffer_free(buf);
        }
        return String::new();
    }
    let slice = unsafe { std::slice::from_raw_parts(buf.ptr, buf.len) };
    let text = String::from_utf8_lossy(slice).into_owned();
    unsafe {
        flightdeck_byte_buffer_free(buf);
    }
    text
}

unsafe fn verify_probe_phase(
    sess: *mut flightdeck_core::FlightDeckSession,
    uid: &CString,
    doc_fleet: &CString,
) -> R {
    let mode_probe = CString::new("bootstrap_probe")?;
    let mode_sync = CString::new("sync")?;
    let empty = CString::new("")?;
    let empty_pull = CString::new(r#"{"doc_id":"fleet","server_seq":0,"ops":[]}"#)?;

    let plan_s = unsafe {
        take_utf8(flightdeck_session_doc_sync_plan_json(
            sess,
            uid.as_ptr(),
            1_000,
            true,
            true,
        ))
    };
    let plan: Value = serde_json::from_str(&plan_s)?;
    assert_eq!(plan.as_array().map(Vec::len), Some(3));
    assert_eq!(plan[0]["mode"], "bootstrap_probe");

    let denied = unsafe {
        take_utf8(flightdeck_session_doc_sync_build_push_json(
            sess,
            uid.as_ptr(),
            doc_fleet.as_ptr(),
            mode_sync.as_ptr(),
            false,
        ))
    };
    assert!(denied.is_empty());

    let probe_req = unsafe {
        take_utf8(flightdeck_session_doc_sync_build_push_json(
            sess,
            uid.as_ptr(),
            doc_fleet.as_ptr(),
            mode_probe.as_ptr(),
            false,
        ))
    };
    let probe_json: Value = serde_json::from_str(&probe_req)?;
    assert_eq!(probe_json["since_seq"], 0);

    let probe_out = unsafe {
        take_utf8(flightdeck_session_doc_sync_apply_response_json(
            sess,
            uid.as_ptr(),
            doc_fleet.as_ptr(),
            mode_probe.as_ptr(),
            200,
            empty_pull.as_ptr(),
            empty.as_ptr(),
            -1,
            1_000,
        ))
    };
    let out_json: Value = serde_json::from_str(&probe_out)?;
    assert_eq!(out_json["action_required"], "probing");
    Ok(())
}

#[test]
fn doc_sync_ffi_bootstrap_probe_and_key_gate() -> R {
    let dir = std::env::temp_dir().join(format!("fd-doc-sync-ffi-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let db = CString::new(dir.join("user.redb").to_string_lossy().as_ref())?;
    let uid = CString::new("pilot-ffi-sub")?;
    let doc_fleet = CString::new("fleet")?;
    let smk = [0x33_u8; 32];

    unsafe {
        let sess = flightdeck_session_new_on(0);
        assert!(!sess.is_null());
        assert!(flightdeck_session_open_user_store(sess, db.as_ptr()));
        verify_probe_phase(sess, &uid, &doc_fleet)?;

        assert!(!flightdeck_session_doc_sync_set_key(sess, smk.as_ptr(), 16));
        assert!(flightdeck_session_doc_sync_set_key(sess, smk.as_ptr(), 32));
        flightdeck_session_doc_sync_mark_dirty(sess, doc_fleet.as_ptr(), 1_005);
        flightdeck_session_doc_sync_notify_foreground(sess);

        let status: Value =
            serde_json::from_str(&take_utf8(flightdeck_session_doc_sync_status_json(sess)))?;
        assert_eq!(status["key_state"]["state"], "ready");
        assert_eq!(status["dirty_docs"], 1);

        flightdeck_session_doc_sync_clear_key(sess);
        let status_after: Value =
            serde_json::from_str(&take_utf8(flightdeck_session_doc_sync_status_json(sess)))?;
        assert_eq!(status_after["key_state"]["state"], "needs_bootstrap_probe");
        flightdeck_session_free(sess);
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn doc_sync_ffi_prf_salt_wrap_and_unwrap() -> R {
    let uid = CString::new("pilot-ffi-sub")?;
    let other_uid = CString::new("pilot-other")?;
    let cred_id = CString::new("cred_ffi_01")?;
    let other_cred = CString::new("cred_ffi_02")?;
    let smk = [0xA9_u8; 32];
    let prf_secret = [0x44_u8; 32];
    let wrong_secret = [0x45_u8; 32];
    let mut global_salt = [0_u8; 32];
    let mut user_salt = [0_u8; 32];

    unsafe {
        assert!(flightdeck_doc_sync_prf_salt(
            std::ptr::null(),
            global_salt.as_mut_ptr()
        ));
        assert!(flightdeck_doc_sync_prf_salt(
            uid.as_ptr(),
            user_salt.as_mut_ptr()
        ));
        assert_ne!(global_salt, user_salt);

        let wrapped_str = take_utf8(flightdeck_doc_sync_wrap_smk_json(
            smk.as_ptr(),
            smk.len(),
            prf_secret.as_ptr(),
            prf_secret.len(),
            global_salt.as_ptr(),
            global_salt.len(),
            uid.as_ptr(),
            cred_id.as_ptr(),
        ));
        let wrapped: Value = serde_json::from_str(&wrapped_str)?;
        assert_eq!(wrapped["kdf_version"], 1);
        let key_id = CString::new(wrapped["key_id"].as_str().ok_or("missing key_id")?)?;
        let b64 = CString::new(
            wrapped["wrapped_smk_b64"]
                .as_str()
                .ok_or("missing wrapped_smk_b64")?,
        )?;

        let mut recovered = [0_u8; 32];
        assert!(flightdeck_doc_sync_unwrap_smk(
            b64.as_ptr(),
            prf_secret.as_ptr(),
            prf_secret.len(),
            uid.as_ptr(),
            cred_id.as_ptr(),
            key_id.as_ptr(),
            recovered.as_mut_ptr(),
        ));
        assert_eq!(recovered, smk);
        assert_unwrap_rejections(
            &b64,
            &prf_secret,
            &wrong_secret,
            &uid,
            &other_uid,
            &cred_id,
            &other_cred,
            &key_id,
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn assert_unwrap_rejections(
    b64: &CString,
    prf_secret: &[u8; 32],
    wrong_secret: &[u8; 32],
    uid: &CString,
    other_uid: &CString,
    cred_id: &CString,
    other_cred: &CString,
    key_id: &CString,
) {
    let mut recovered = [0_u8; 32];
    unsafe {
        assert!(!flightdeck_doc_sync_unwrap_smk(
            b64.as_ptr(),
            wrong_secret.as_ptr(),
            wrong_secret.len(),
            uid.as_ptr(),
            cred_id.as_ptr(),
            key_id.as_ptr(),
            recovered.as_mut_ptr(),
        ));
        assert!(!flightdeck_doc_sync_unwrap_smk(
            b64.as_ptr(),
            prf_secret.as_ptr(),
            prf_secret.len(),
            other_uid.as_ptr(),
            cred_id.as_ptr(),
            key_id.as_ptr(),
            recovered.as_mut_ptr(),
        ));
        assert!(!flightdeck_doc_sync_unwrap_smk(
            b64.as_ptr(),
            prf_secret.as_ptr(),
            prf_secret.len(),
            uid.as_ptr(),
            other_cred.as_ptr(),
            key_id.as_ptr(),
            recovered.as_mut_ptr(),
        ));
    }
}
