#![allow(missing_docs)]

use flightdeck_link::cockpit_feed::{
    COCKPIT_FEED_VERSION, CockpitFeedError, CockpitFrameHeader, CockpitMsgType,
    CockpitStatePayload, DecodedCockpitFrame, FLAG_HAS_AIRDATA, FLAG_HAS_ATTITUDE,
    FLAG_HAS_POSITION, FLAG_HAS_RATES, MAX_TRAFFIC_BATCH_TARGETS, PRIO_CONNEXT_AHRS_GNSS,
    ReplayTracker, SRC_CONNEXT_AHRS, SRC_CONNEXT_GNSS, STATE_FRAME_LEN,
    TRAFFIC_BATCH_MAX_FRAME_LEN, TrafficBatchEntry, TrafficBatchPayload, decode_frame,
    derive_cockpit_feed_key, encode_state_frame, encode_traffic_batch_frame, uid_hash_hex,
};

fn sample_header(sender_id: u64, epoch: u32, seq: u32) -> CockpitFrameHeader {
    CockpitFrameHeader {
        version: COCKPIT_FEED_VERSION,
        msg_type: CockpitMsgType::AttitudeNavState,
        source_priority: PRIO_CONNEXT_AHRS_GNSS,
        flags: FLAG_HAS_ATTITUDE | FLAG_HAS_RATES | FLAG_HAS_POSITION | FLAG_HAS_AIRDATA,
        sender_id,
        seq,
        nonce_epoch: epoch,
    }
}

fn sample_state() -> CockpitStatePayload {
    CockpitStatePayload {
        tx_mono_us: 12_345_678,
        rx_to_tx_us: 420,
        source_mask: SRC_CONNEXT_AHRS | SRC_CONNEXT_GNSS,
        reserved: 0,
        att_quat_body_to_enu: [0.965_925_8, 0.0, 0.258_819, 0.0],
        body_rates_rps: [0.05, std::f32::consts::FRAC_PI_6, -0.02],
        lat_deg: 40.689_531,
        lon_deg: -74.174_462,
        alt_msl_m: 1_676.4,
        baro_alt_ft: 5_500.0,
        ias_kt: 112.5,
        gs_kt: 118.0,
        track_true_deg: 218.4,
        vsi_fpm: 350.0,
        heading_mag_deg: 231.0,
    }
}

#[test]
fn state_frame_round_trip_and_exact_wire_length() {
    let key = derive_cockpit_feed_key(&[0xA5_u8; 32], "oidc:pilot-1");
    let hdr = sample_header(0x0102_0304_0506_0708, 77, 1);
    let state = sample_state();
    let mut wire = [0_u8; STATE_FRAME_LEN];
    let len = encode_state_frame(&key, &hdr, &state, &mut wire).ok();
    assert_eq!(len, Some(128));
    assert_eq!(wire.get(0..4), Some(b"SKFD".as_slice()));

    let mut replay = ReplayTracker::new();
    let decoded = decode_frame(&key, &wire, &mut replay);
    assert!(matches!(
        decoded,
        Ok(DecodedCockpitFrame::State { header, payload }) if header == hdr && payload == state
    ));
}

#[test]
fn wrong_key_tampered_aad_and_tampered_ciphertext_fail_without_poisoning_replay() {
    let key = derive_cockpit_feed_key(&[0x11_u8; 32], "user-a");
    let wrong_key = derive_cockpit_feed_key(&[0x22_u8; 32], "user-a");
    let hdr = sample_header(99, 10, 5);
    let state = sample_state();
    let mut wire = [0_u8; STATE_FRAME_LEN];
    assert!(encode_state_frame(&key, &hdr, &state, &mut wire).is_ok());

    let mut replay = ReplayTracker::new();
    assert_eq!(
        decode_frame(&wrong_key, &wire, &mut replay),
        Err(CockpitFeedError::AuthFailed)
    );

    let mut bad_aad = wire;
    if let Some(b) = bad_aad.get_mut(6) {
        *b ^= 0x01;
    }
    assert_eq!(
        decode_frame(&key, &bad_aad, &mut replay),
        Err(CockpitFeedError::AuthFailed)
    );

    let mut bad_ct = wire;
    if let Some(b) = bad_ct.get_mut(40) {
        *b ^= 0x80;
    }
    assert_eq!(
        decode_frame(&key, &bad_ct, &mut replay),
        Err(CockpitFeedError::AuthFailed)
    );

    // Legitimate packet with the same (sender_id, epoch, seq) must still succeed.
    assert!(decode_frame(&key, &wire, &mut replay).is_ok());
}

#[test]
fn replay_window_handles_reorder_duplicates_stale_and_epoch_retirement() {
    let key = derive_cockpit_feed_key(&[0x42_u8; 32], "user-replay");
    let mut replay = ReplayTracker::new();
    let state = sample_state();
    let mut wire = [0_u8; STATE_FRAME_LEN];

    assert!(encode_state_frame(&key, &sample_header(7, 1, 10), &state, &mut wire).is_ok());
    assert!(decode_frame(&key, &wire, &mut replay).is_ok());
    // Duplicate rejected.
    assert_eq!(
        decode_frame(&key, &wire, &mut replay),
        Err(CockpitFeedError::ReplayRejected)
    );
    // Out-of-order within 64 accepted once, rejected second time.
    assert!(encode_state_frame(&key, &sample_header(7, 1, 8), &state, &mut wire).is_ok());
    assert!(decode_frame(&key, &wire, &mut replay).is_ok());
    assert_eq!(
        decode_frame(&key, &wire, &mut replay),
        Err(CockpitFeedError::ReplayRejected)
    );
    // Jump ahead past 64 makes seq 10 stale.
    assert!(encode_state_frame(&key, &sample_header(7, 1, 100), &state, &mut wire).is_ok());
    assert!(decode_frame(&key, &wire, &mut replay).is_ok());
    assert!(encode_state_frame(&key, &sample_header(7, 1, 10), &state, &mut wire).is_ok());
    assert_eq!(
        decode_frame(&key, &wire, &mut replay),
        Err(CockpitFeedError::ReplayRejected)
    );
    // Restarting sender with new epoch resets seq cleanly and retires epoch 1.
    assert!(encode_state_frame(&key, &sample_header(7, 2, 1), &state, &mut wire).is_ok());
    assert!(decode_frame(&key, &wire, &mut replay).is_ok());
    assert!(encode_state_frame(&key, &sample_header(7, 1, 200), &state, &mut wire).is_ok());
    assert_eq!(
        decode_frame(&key, &wire, &mut replay),
        Err(CockpitFeedError::ReplayRejected)
    );
}

#[test]
fn traffic_batch_round_trips_for_0_1_and_16_targets_under_mtu() {
    let key = derive_cockpit_feed_key(&[0x77_u8; 32], "user-traffic");
    for count in [0_usize, 1, MAX_TRAFFIC_BATCH_TARGETS] {
        let mut targets = Vec::with_capacity(count);
        for idx in 0..count {
            targets.push(TrafficBatchEntry {
                icao24: 0x00A1_2300 + idx as u32,
                lat_deg: 40.7 + idx as f64 * 0.01,
                lon_deg: -74.2 - idx as f64 * 0.01,
                alt_ft: 3_500.0 + idx as f32 * 200.0,
                track_deg: (idx as f32 * 20.0) % 360.0,
                gs_kt: 145.0,
                vs_fpm: -400,
                callsign: *b"N918SK\0\0",
                source_mask: 0x03,
                flags: 0x01,
                obs_age_ms: (idx * 250) as u16,
            });
        }
        let payload = TrafficBatchPayload {
            tx_mono_us: 99_000_000,
            ownship_icao24: 0x00AD_99B0,
            targets,
        };
        let hdr = CockpitFrameHeader {
            msg_type: CockpitMsgType::TrafficBatch,
            ..sample_header(55, 3, 1 + count as u32)
        };
        let frame = encode_traffic_batch_frame(&key, &hdr, &payload);
        assert!(frame.is_ok());
        if let Ok(bytes) = frame {
            assert!(bytes.len() <= TRAFFIC_BATCH_MAX_FRAME_LEN);
            assert_eq!(TRAFFIC_BATCH_MAX_FRAME_LEN, 824);
            assert!(bytes.len() <= 1_100);
            let mut replay = ReplayTracker::new();
            let decoded = decode_frame(&key, &bytes, &mut replay);
            assert!(matches!(
                decoded,
                Ok(DecodedCockpitFrame::Traffic { payload: out, .. }) if out == payload
            ));
        }
    }
}

#[test]
fn hkdf_domain_separation_and_uid_hash_are_deterministic() {
    let smk = [0x99_u8; 32];
    let k1 = derive_cockpit_feed_key(&smk, "alice");
    let k2 = derive_cockpit_feed_key(&smk, "alice");
    let k3 = derive_cockpit_feed_key(&smk, "bob");
    assert_eq!(k1, k2);
    assert_ne!(k1, k3);
    assert_ne!(k1, smk);
    let h1 = uid_hash_hex("alice");
    let h2 = uid_hash_hex("bob");
    assert_eq!(h1.len(), 8);
    assert_eq!(h1, uid_hash_hex("alice"));
    assert_ne!(h1, h2);
}
