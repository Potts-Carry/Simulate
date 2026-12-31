#![allow(missing_docs)]

use flightdeck_core::fusion::math::Quat64;
use flightdeck_core::{FlightDeckSession, PlanetaryReference};
use flightdeck_link::cockpit_feed::{
    COCKPIT_FEED_VERSION, CockpitFrameHeader, CockpitMsgType, CockpitStatePayload,
    DecodedCockpitFrame, FLAG_HAS_ATTITUDE, FLAG_HAS_POSITION, FLAG_HAS_RATES,
    PRIO_CONNEXT_AHRS_GNSS, ReplayTracker, SRC_CONNEXT_AHRS, SRC_CONNEXT_GNSS, STATE_FRAME_LEN,
    decode_frame, encode_state_frame,
};

type R = Result<(), Box<dyn std::error::Error>>;

fn send_state(sess: &mut FlightDeckSession, key: &[u8; 32], ts_us: u64, q: Quat64) {
    let hdr = CockpitFrameHeader {
        version: COCKPIT_FEED_VERSION,
        msg_type: CockpitMsgType::AttitudeNavState,
        source_priority: PRIO_CONNEXT_AHRS_GNSS,
        flags: FLAG_HAS_ATTITUDE | FLAG_HAS_RATES | FLAG_HAS_POSITION,
        sender_id: 77,
        seq: 1,
        nonce_epoch: 1,
    };
    let payload = CockpitStatePayload {
        tx_mono_us: ts_us,
        rx_to_tx_us: 500,
        source_mask: SRC_CONNEXT_AHRS | SRC_CONNEXT_GNSS,
        att_quat_body_to_enu: [q.w as f32, q.x as f32, q.y as f32, q.z as f32],
        lat_deg: 40.6895,
        lon_deg: -74.1745,
        alt_msl_m: 1_000.0,
        gs_kt: 120.0,
        track_true_deg: 90.0,
        ..CockpitStatePayload::default()
    };
    let mut wire = [0_u8; STATE_FRAME_LEN];
    assert!(encode_state_frame(key, &hdr, &payload, &mut wire).is_ok());
    let _ = sess.ingest_cockpit_feed_datagram(&wire, ts_us, ts_us / 1_000);
}

#[test]
fn emitter_packs_raw_position_without_double_extrapolation() -> R {
    let key = [0x91_u8; 32];
    let mut tx = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    tx.configure_cockpit_feed(88, "pilot-1", true);
    tx.set_cockpit_feed_key(key);

    let q = Quat64::from_aviation_euler(0.0, 0.0, 0.0);
    send_state(&mut tx, &key, 10_000_000, q);
    let inet = br#"{"ac":[{"hex":"a55555","flight":"TEST1   ","lat":40.71,"lon":-74.16,"alt_baro":3500,"gs":194.384,"track":0.0,"type":"adsb_icao","nic":8,"nac_p":9,"seen_pos":0.0}]}"#;
    assert_eq!(tx.ingest_internet_adsb_json(inet, 10_000), 1);

    let _ = tx.render_frame(10_600)?;
    let wire = tx
        .encode_cockpit_feed_traffic(10_600_000)
        .ok_or("expected encoded traffic batch")?;
    let mut replay = ReplayTracker::new();
    let DecodedCockpitFrame::Traffic { payload, .. } = decode_frame(&key, &wire, &mut replay)?
    else {
        return Err("expected Traffic frame".into());
    };
    let entry = payload
        .targets
        .iter()
        .find(|t| t.icao24 == 0x00A5_5555)
        .ok_or("missing emitted target")?;
    assert!(
        (entry.lat_deg - 40.71).abs() < 1e-5,
        "emitter must pack unextrapolated raw lat (40.71), got {}",
        entry.lat_deg
    );
    assert!(
        entry.obs_age_ms >= 550 && entry.obs_age_ms <= 650,
        "expected obs_age_ms ~600, got {}",
        entry.obs_age_ms
    );

    let mut rx = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    rx.set_cockpit_feed_key(key);
    send_state(&mut rx, &key, 10_600_000, q);
    assert_eq!(
        rx.ingest_cockpit_feed_datagram(&wire, 10_600_000, 10_600),
        2
    );
    let snap0 = rx.render_frame(10_600)?;
    let lat0 = snap0
        .traffic
        .iter()
        .find(|t| t.address_hex == "A55555")
        .map(|t| t.latitude_deg)
        .ok_or("missing rx target at 10.6s")?;
    assert!(
        lat0 > 40.7103 && lat0 < 40.7108,
        "expected single extrapolation (~40.71054), got {lat0}"
    );
    Ok(())
}

#[test]
fn extrapolation_does_not_renew_ground_speed() -> R {
    let mut rx = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    rx.set_source_mode(flightdeck_core::TelemetrySourceMode::ConnextLive);
    let key = [0x91_u8; 32];
    rx.set_cockpit_feed_key(key);
    send_state(
        &mut rx,
        &key,
        10_000_000,
        Quat64::from_aviation_euler(0., 0., 0.),
    );
    rx.render_frame(12_400)?;
    for now in [13_000, 13_001] {
        let status: serde_json::Value =
            serde_json::from_str(&rx.surveillance_and_panel_status_json_at(now))?;
        assert_eq!(
            status
                .get("speed_fresh")
                .and_then(serde_json::Value::as_bool),
            Some(now == 13_000)
        );
    }
    Ok(())
}
