use std::ffi::CString;
use std::slice;

use flightdeck_core::FlightDeckSession;
use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_byte_buffer_free, flightdeck_cockpit_feed_uid_hash_hex,
    flightdeck_session_cockpit_feed_configure, flightdeck_session_cockpit_feed_encode_state,
    flightdeck_session_cockpit_feed_encode_traffic,
    flightdeck_session_cockpit_feed_ingest_datagram, flightdeck_session_cockpit_feed_note_panel_rx,
    flightdeck_session_cockpit_feed_set_key, flightdeck_session_cockpit_feed_set_render_mono_us,
    flightdeck_session_cockpit_feed_status_json, flightdeck_session_free,
    flightdeck_session_ingest_internet_adsb_json, flightdeck_session_ingest_xplane_udp,
    flightdeck_session_new_on, flightdeck_session_render_frame,
    flightdeck_session_set_suppress_internet_adsb_in_xr,
};

fn take_buf(buf: FlightDeckByteBuffer) -> Vec<u8> {
    if buf.ptr.is_null() || buf.len == 0 {
        unsafe { flightdeck_byte_buffer_free(buf) };
        return Vec::new();
    }
    let out = unsafe { slice::from_raw_parts(buf.ptr, buf.len) }.to_vec();
    unsafe { flightdeck_byte_buffer_free(buf) };
    out
}

unsafe fn setup_session(
    sender_id: u64,
    uid: &CString,
    key: &[u8; 32],
    enabled: bool,
) -> *mut FlightDeckSession {
    let sess = flightdeck_session_new_on(0);
    assert!(!sess.is_null());
    assert!(unsafe {
        flightdeck_session_cockpit_feed_configure(sess, sender_id, uid.as_ptr(), enabled)
    });
    assert!(unsafe { flightdeck_session_cockpit_feed_set_key(sess, key.as_ptr(), key.len()) });
    sess
}

#[test]
fn cockpit_feed_ffi_end_to_end_state_traffic_and_fdkf_frame() {
    let key = [0x4D_u8; 32];
    let uid = CString::new("oidc:pilot-ffi").unwrap();
    let hash_bytes = take_buf(unsafe { flightdeck_cockpit_feed_uid_hash_hex(uid.as_ptr()) });
    assert_eq!(hash_bytes.len(), 8);

    unsafe {
        let tx = setup_session(101, &uid, &key, true);
        let rx = setup_session(202, &uid, &key, false);

        flightdeck_session_cockpit_feed_note_panel_rx(tx, 1_000_000);
        for pkt in [
            b"XGPSMSFS,-74.1745,40.6895,500.0,90.0,60.0".as_slice(),
            b"XATTMSFS,92.0,4.0,16.5".as_slice(),
            b"XTRAMSFS,1122334,40.70,-74.16,2200,0,1,270.0,120.0,N918SK".as_slice(),
        ] {
            let _ = flightdeck_session_ingest_xplane_udp(tx, pkt.as_ptr(), pkt.len(), 1_000);
        }

        let mut wire = [0_u8; 128];
        let n = flightdeck_session_cockpit_feed_encode_state(tx, 1_001_000, wire.as_mut_ptr(), 128);
        assert_eq!(n, 128);
        let traffic = take_buf(flightdeck_session_cockpit_feed_encode_traffic(
            tx, 1_100_000,
        ));
        assert!(!traffic.is_empty());

        assert_eq!(
            flightdeck_session_cockpit_feed_ingest_datagram(rx, wire.as_ptr(), n, 1_003_000, 1_003),
            1
        );
        assert_eq!(
            flightdeck_session_cockpit_feed_ingest_datagram(
                rx,
                traffic.as_ptr(),
                traffic.len(),
                1_103_000,
                1_103
            ),
            2
        );
        flightdeck_session_cockpit_feed_set_render_mono_us(rx, 1_005_000);
        assert!(take_buf(flightdeck_session_render_frame(rx, 1_005)).starts_with(b"FDKF"));

        let status = String::from_utf8(take_buf(flightdeck_session_cockpit_feed_status_json(
            rx, 1_005,
        )))
        .unwrap();
        assert!(status.contains("\"active_sender_id\":101"));
        assert!(status.contains("\"rx_packets\":2"));

        let inet = br#"{"ac":[{"hex":"f00123","flight":"NET999  ","lat":40.71,"lon":-74.16,"alt_baro":4000,"gs":200.0,"track":90.0,"type":"adsb_icao","nic":8,"nac_p":9,"seen_pos":0.5}]}"#;
        assert_eq!(
            flightdeck_session_ingest_internet_adsb_json(rx, inet.as_ptr(), inet.len(), 1_110),
            1
        );
        flightdeck_session_set_suppress_internet_adsb_in_xr(rx, true);
        let suppressed_frame = take_buf(flightdeck_session_render_frame(rx, 1_115));
        assert!(suppressed_frame.starts_with(b"FDKF"));
        assert!(!suppressed_frame.windows(6).any(|w| w == b"NET999"));
        assert!(suppressed_frame.windows(6).any(|w| w == b"N918SK"));
        flightdeck_session_free(tx);
        flightdeck_session_free(rx);
    }
}
