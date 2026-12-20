use std::ffi::CString;
use std::slice;

use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_byte_buffer_free, flightdeck_session_free,
    flightdeck_session_hwd_config_json, flightdeck_session_new_on,
    flightdeck_session_ssi_apply_intent_json, flightdeck_session_ssi_frame_json,
    flightdeck_session_ssi_step,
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

        let zoom_out = CString::new(r#"{"type":"pinch_zoom","factor":0.001}"#).unwrap();
        assert!(flightdeck_session_ssi_apply_intent_json(
            sess,
            zoom_out.as_ptr()
        ));
        let globe = take_string(flightdeck_session_ssi_frame_json(sess, 1_050));
        assert!(globe.contains(r#""zoom_scale_m_per_m":45000000.0"#));
        assert!(globe.contains(r#""edge_fade_active":false"#));

        let zoom_in = CString::new(r#"{"type":"pinch_zoom","factor":100000.0}"#).unwrap();
        assert!(flightdeck_session_ssi_apply_intent_json(
            sess,
            zoom_in.as_ptr()
        ));
        let local = take_string(flightdeck_session_ssi_frame_json(sess, 1_060));
        assert!(local.contains(r#""zoom_scale_m_per_m":1500.0"#));
        assert!(local.contains(r#""edge_fade_active":true"#));
        assert!(local.contains(r#""orientation_mode":"north_up""#));
        assert!(local.contains(r#""effective_map_bearing_deg":0.0"#));

        let toggle_orientation = CString::new(r#"{"type":"toggle_orientation_mode"}"#).unwrap();
        assert!(flightdeck_session_ssi_apply_intent_json(
            sess,
            toggle_orientation.as_ptr()
        ));
        let heading = take_string(flightdeck_session_ssi_frame_json(sess, 1_070));
        assert!(heading.contains(r#""orientation_mode":"heading_up""#));
        assert!(flightdeck_session_ssi_apply_intent_json(
            sess,
            toggle_orientation.as_ptr()
        ));
        let back_north = take_string(flightdeck_session_ssi_frame_json(sess, 1_080));
        assert!(back_north.contains(r#""orientation_mode":"north_up""#));
        assert!(back_north.contains(r#""effective_map_bearing_deg":0.0"#));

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

        assert!(take_string(flightdeck_session_hwd_config_json(std::ptr::null())).is_empty());
        let cfg = take_string(flightdeck_session_hwd_config_json(sess));
        assert!(cfg.contains(r#""ssi_pitch_deg":-25.0"#));
        assert!(cfg.contains(r#""ssi_yaw_deg":30.0"#));
        assert!(cfg.contains(r#""ssi_distance_m":0.78"#));
        assert!(cfg.contains(r#""runway_max_count":8"#));
        assert!(cfg.contains(r#""traffic_ssi_max_count":16"#));
        assert!(cfg.contains(r#""ownship_silhouette_norm""#));
        flightdeck_session_free(sess);
    }
}
