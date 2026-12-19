#![allow(missing_docs)]

use flightdeck_core::fusion::math::{Quat64, Vec3};
use flightdeck_core::{DeviceImuSample, FlightDeckSession, PlanetaryReference};
use flightdeck_link::cockpit_feed::{
    COCKPIT_FEED_VERSION, CockpitFrameHeader, CockpitMsgType, CockpitStatePayload,
    FLAG_HAS_ATTITUDE, FLAG_HAS_POSITION, FLAG_HAS_RATES, FLAG_MOUNT_CAGED, PRIO_CONNEXT_AHRS_GNSS,
    PRIO_GDL90_AHRS_GNSS, SRC_CONNEXT_AHRS, SRC_CONNEXT_GNSS, SRC_GDL90_AHRS, SRC_GDL90_GNSS,
    STATE_FRAME_LEN, derive_cockpit_feed_key, encode_state_frame,
};

type R = Result<(), Box<dyn std::error::Error>>;

#[allow(clippy::too_many_arguments)]
fn make_state_wire(
    key: &[u8; 32],
    sender_id: u64,
    seq: u32,
    prio: u8,
    src_mask: u16,
    tx_us: u64,
    q: Quat64,
    rates: [f32; 3],
) -> [u8; STATE_FRAME_LEN] {
    let hdr = CockpitFrameHeader {
        version: COCKPIT_FEED_VERSION,
        msg_type: CockpitMsgType::AttitudeNavState,
        source_priority: prio,
        flags: FLAG_HAS_ATTITUDE | FLAG_HAS_RATES | FLAG_HAS_POSITION,
        sender_id,
        seq,
        nonce_epoch: 1,
    };
    let payload = CockpitStatePayload {
        tx_mono_us: tx_us,
        rx_to_tx_us: 500,
        source_mask: src_mask,
        att_quat_body_to_enu: [q.w as f32, q.x as f32, q.y as f32, q.z as f32],
        body_rates_rps: rates,
        lat_deg: 40.6895,
        lon_deg: -74.1745,
        alt_msl_m: 1000.0,
        gs_kt: 120.0,
        track_true_deg: 90.0,
        ..CockpitStatePayload::default()
    };
    let mut wire = [0_u8; STATE_FRAME_LEN];
    assert!(encode_state_frame(key, &hdr, &payload, &mut wire).is_ok());
    wire
}

#[test]
fn forward_prediction_beats_zoh_and_clamps_on_dropout() -> R {
    let smk = [0x55_u8; 32];
    let key = derive_cockpit_feed_key(&smk, "pilot-1");
    let mut rx = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    rx.configure_cockpit_feed(999, "pilot-1", true);
    rx.set_doc_sync_master_key(smk);

    let roll_rate_dps = 30.0_f64;
    let roll_rate_rps = roll_rate_dps.to_radians();
    let mut pred_sq_err = 0.0_f64;
    let mut zoh_sq_err = 0.0_f64;
    let mut samples = 0_usize;

    // 10 Hz updates sampled at 90 Hz (~11.11 ms steps).
    for tick in 0..9_usize {
        let rx_us = (tick as u64) * 100_000;
        let rx_ms = rx_us / 1_000;
        let true_roll_at_rx = roll_rate_dps * (rx_us as f64 * 1e-6);
        let q = Quat64::from_aviation_euler(90.0, 2.0, true_roll_at_rx);
        let wire = make_state_wire(
            &key,
            10,
            (tick + 1) as u32,
            PRIO_CONNEXT_AHRS_GNSS,
            SRC_CONNEXT_AHRS | SRC_CONNEXT_GNSS,
            rx_us.saturating_sub(2_500),
            q,
            [0.0, roll_rate_rps as f32, 0.0],
        );
        assert_eq!(rx.ingest_cockpit_feed_datagram(&wire, rx_us, rx_ms), 1);
        for sub in 1..9_u64 {
            let render_us = rx_us + sub * 11_111;
            let render_ms = render_us / 1_000;
            rx.set_cockpit_feed_render_mono_us(render_us);
            let snap = rx.render_frame(render_ms)?;
            let true_roll = roll_rate_dps * (render_us as f64 * 1e-6);
            let got_roll = snap.ownship.roll_deg.unwrap_or(0.0);
            pred_sq_err += (got_roll - true_roll).powi(2);
            zoh_sq_err += (true_roll_at_rx - true_roll).powi(2);
            samples += 1;
        }
    }
    let pred_rms = (pred_sq_err / samples as f64).sqrt();
    let zoh_rms = (zoh_sq_err / samples as f64).sqrt();
    assert!(
        pred_rms < zoh_rms * 0.35,
        "pred={pred_rms:.3} zoh={zoh_rms:.3}"
    );

    // Dropout beyond 80 ms must clamp lead and stop diverging.
    rx.set_cockpit_feed_render_mono_us(1_500_000);
    let clamped_snap = rx.render_frame(1_500)?;
    let last_roll = roll_rate_dps * 0.8;
    let delta = (clamped_snap.ownship.roll_deg.unwrap_or(0.0) - last_roll).abs();
    assert!(delta <= 2.6, "dropout roll jumped by {delta:.3} deg");
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn send_state(
    rx: &mut FlightDeckSession,
    key: &[u8; 32],
    id: u64,
    seq: u32,
    prio: u8,
    src: u16,
    t_us: u64,
    q: Quat64,
) {
    let w = make_state_wire(key, id, seq, prio, src, t_us, q, [0.0; 3]);
    assert_eq!(rx.ingest_cockpit_feed_datagram(&w, t_us, t_us / 1_000), 1);
}

#[test]
fn multi_sender_arbitration_fails_over_after_300ms_and_hysteresis_promotes() -> R {
    let key = [0xAA_u8; 32];
    let mut rx = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    rx.set_cockpit_feed_key(key);

    let (iphone_id, ipad_id) = (1001_u64, 2002_u64);
    let q_ip = Quat64::from_aviation_euler(10.0, 1.0, 15.0);
    let q_pd = Quat64::from_aviation_euler(20.0, 2.0, -5.0);
    let ip_src = SRC_CONNEXT_AHRS | SRC_CONNEXT_GNSS;
    let pd_src = SRC_GDL90_AHRS | SRC_GDL90_GNSS;

    send_state(
        &mut rx,
        &key,
        iphone_id,
        1,
        PRIO_CONNEXT_AHRS_GNSS,
        ip_src,
        1_000,
        q_ip,
    );
    send_state(
        &mut rx,
        &key,
        ipad_id,
        1,
        PRIO_GDL90_AHRS_GNSS,
        pd_src,
        50_000,
        q_pd,
    );
    assert!(rx.cockpit_feed_status_json(50).contains("1001"));

    send_state(
        &mut rx,
        &key,
        ipad_id,
        2,
        PRIO_GDL90_AHRS_GNSS,
        pd_src,
        350_000,
        q_pd,
    );
    assert!(rx.cockpit_feed_status_json(350).contains("2002"));

    for (seq, t_us, expected) in [
        (2, 400_000, "2002"),
        (3, 450_000, "2002"),
        (4, 500_000, "1001"),
    ] {
        send_state(
            &mut rx,
            &key,
            iphone_id,
            seq,
            PRIO_CONNEXT_AHRS_GNSS,
            ip_src,
            t_us,
            q_ip,
        );
        assert!(rx.cockpit_feed_status_json(t_us / 1_000).contains(expected));
    }
    Ok(())
}

#[test]
fn uncaged_device_imu_never_emits_and_caged_imu_emits_with_flag() -> R {
    let key = [0x33_u8; 32];
    let mut tx = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    tx.configure_cockpit_feed(77, "pilot-cage", true);
    tx.set_cockpit_feed_key(key);

    tx.ingest_device_imu(
        DeviceImuSample {
            gyro_screen_rps: Vec3::new(0.0, 0.0, 0.0),
            specific_force_screen_g: Vec3::new(0.0, 0.94, 0.34),
            magnetic_heading_deg: Some(180.0),
        },
        100,
    );
    let mut buf = [0_u8; STATE_FRAME_LEN];
    assert!(tx.encode_cockpit_feed_state(100_000, &mut buf).is_none());

    assert!(tx.cage_attitude_zero());
    let len = tx.encode_cockpit_feed_state(120_000, &mut buf);
    assert_eq!(len, Some(STATE_FRAME_LEN));
    assert_ne!(buf.get(7).copied().unwrap_or(0) & FLAG_MOUNT_CAGED, 0);
    assert_eq!(buf.get(6).copied(), Some(20));
    Ok(())
}

#[test]
fn xplane_att_and_gdl90_round_trip_with_traffic_batch() -> R {
    let key = [0x7E_u8; 32];
    let mut tx = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    tx.configure_cockpit_feed(501, "pilot-t", true);
    tx.set_cockpit_feed_key(key);
    tx.note_cockpit_panel_rx_mono_us(1_000_000);
    let _ = tx.ingest_xplane_udp_bytes(b"XGPSMSFS,-74.1745,40.6895,500.0,90.0,60.0", 1_000);
    let _ = tx.ingest_xplane_udp_bytes(b"XATTMSFS,95.0,3.5,-12.0", 1_000);
    let _ = tx.ingest_xplane_udp_bytes(
        b"XTRAMSFS,1122334,40.70,-74.16,1800,0,1,270.0,115.0,N738EC",
        1_000,
    );

    let mut state_buf = [0_u8; STATE_FRAME_LEN];
    assert_eq!(
        tx.encode_cockpit_feed_state(1_001_000, &mut state_buf),
        Some(STATE_FRAME_LEN)
    );
    let traffic_buf = tx
        .encode_cockpit_feed_traffic(1_100_000)
        .ok_or("missing traffic batch")?;

    let mut rx = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    rx.set_cockpit_feed_key(key);
    assert_eq!(
        rx.ingest_cockpit_feed_datagram(&state_buf, 1_003_000, 1_003),
        1
    );
    assert_eq!(
        rx.ingest_cockpit_feed_datagram(&traffic_buf, 1_103_000, 1_103),
        2
    );
    rx.set_cockpit_feed_render_mono_us(1_105_000);
    let snap = rx.render_frame(1_105)?;
    assert!(snap.ownship.gnss_valid);
    assert!((snap.ownship.roll_deg.unwrap_or(0.0) - (-12.0)).abs() < 0.5);
    assert_eq!(snap.traffic.len(), 1);
    assert_eq!(
        snap.traffic.first().map(|t| t.callsign.as_str()),
        Some("N738EC")
    );
    Ok(())
}

#[test]
fn panel_ahrs_is_never_polluted_by_violent_uncaged_device_imu() -> R {
    let key = [0x61_u8; 32];
    let mut tx = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    tx.configure_cockpit_feed(303, "pilot-iso", true);
    tx.set_cockpit_feed_key(key);
    tx.note_cockpit_panel_rx_mono_us(1_000_000);
    let _ = tx.ingest_xplane_udp_bytes(b"XGPSMSFS,-74.1745,40.6895,500.0,90.0,60.0", 1_000);
    let _ = tx.ingest_xplane_udp_bytes(b"XATTMSFS,90.0,2.0,10.0", 1_000);
    tx.ingest_device_imu(
        DeviceImuSample {
            gyro_screen_rps: Vec3::new(3.0, -2.5, 4.0),
            specific_force_screen_g: Vec3::new(0.85, -0.45, 0.25),
            magnetic_heading_deg: Some(315.0),
        },
        1_002,
    );

    let mut wire = [0_u8; STATE_FRAME_LEN];
    assert_eq!(
        tx.encode_cockpit_feed_state(1_003_000, &mut wire),
        Some(STATE_FRAME_LEN)
    );
    assert_eq!(wire.get(7).copied().unwrap_or(0) & FLAG_MOUNT_CAGED, 0);

    let mut rx = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    rx.set_cockpit_feed_key(key);
    assert_eq!(rx.ingest_cockpit_feed_datagram(&wire, 1_005_000, 1_005), 1);
    rx.set_cockpit_feed_render_mono_us(1_005_000);
    let snap = rx.render_frame(1_005)?;
    assert!((snap.ownship.roll_deg.unwrap_or(99.0) - 10.0).abs() < 0.5);
    assert!((snap.ownship.pitch_deg.unwrap_or(99.0) - 2.0).abs() < 0.5);
    Ok(())
}
