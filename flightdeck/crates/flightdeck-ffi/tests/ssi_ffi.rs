use std::ffi::CString;
use std::slice;

use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_byte_buffer_free, flightdeck_session_free,
    flightdeck_session_new_on, flightdeck_session_ssi_apply_intent_json,
    flightdeck_session_ssi_frame_json, flightdeck_session_ssi_step,
};

fn take_string(buf: FlightDeckByteBuffer) -> String {
    if buf.ptr.is_null() || buf.len == 0 {
        unsafe { flightdeck_byte_buffer_free(buf) };
        return String::new();
    }
    let out = unsafe { slice::from_raw_parts(buf.ptr, buf.len) }.to_vec();
    unsafe { flightdeck_byte_buffer_free(buf) };
    String::from_utf8(out).unwrap_or_default()
}

#[test]
fn ssi_ffi_intent_step_and_frame_json_round_trip() {
    unsafe {
        assert!(!flightdeck_session_ssi_apply_intent_json(
            std::ptr::null_mut(),
            std::ptr::null()
        ));
        let sess = flightdeck_session_new_on(0);
        assert!(!sess.is_null());

        let cyl = CString::new(r#"{"type":"set_clip_shape","shape":"cylinder"}"#).unwrap();
        assert!(flightdeck_session_ssi_apply_intent_json(sess, cyl.as_ptr()));
        let bad = CString::new(r#"{"type":"nope"}"#).unwrap();
        assert!(!flightdeck_session_ssi_apply_intent_json(
            sess,
            bad.as_ptr()
        ));

        let initial = take_string(flightdeck_session_ssi_frame_json(sess, 1_000));
        assert!(initial.contains(r#""kind":"cylindrical""#));
        assert!(initial.contains(r#""opaque_environment":false"#));

        let toggle = CString::new(r#"{"type":"toggle_vr_planning"}"#).unwrap();
        assert!(flightdeck_session_ssi_apply_intent_json(
            sess,
            toggle.as_ptr()
        ));
        flightdeck_session_ssi_step(sess, 0.25);
        flightdeck_session_ssi_step(sess, 0.25);

        let vr = take_string(flightdeck_session_ssi_frame_json(sess, 1_500));
        assert!(vr.contains(r#""mode":"vr_planning""#));
        assert!(vr.contains(r#""kind":"unbounded""#));
        assert!(vr.contains(r#""opaque_environment":true"#));
        flightdeck_session_free(sess);
    }
}
