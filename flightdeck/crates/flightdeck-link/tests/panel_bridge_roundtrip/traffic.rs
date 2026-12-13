use std::error::Error;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::Duration;

use flightdeck_link::connext::device::DeviceAuthMode;
use flightdeck_link::connext::telemetry_encode::encode_traffic_record;
use flightdeck_link::connext::{ConnextEvent, ConnextIngestor};
use flightdeck_link::gdl90::Gdl90ParticipantReport;
use flightdeck_link::panel_bridge::{PanelBridgeConfig, PanelBridgeServer};
use world::surveillance::{AddressNamespace, EmitterCategory};

use super::sample_telemetry_frame;

fn sample_traffic_target(traffic_alert: bool) -> Gdl90ParticipantReport {
    Gdl90ParticipantReport {
        namespace: AddressNamespace::Icao,
        address: 0xA1_2345,
        latitude_deg: 40.662,
        longitude_deg: -74.285,
        pressure_altitude_ft: Some(3_400),
        track_or_heading_deg: Some(58.0),
        horizontal_speed_kt: Some(195.0),
        vertical_speed_fpm: Some(320.0),
        airborne: true,
        nic: 9,
        nac_p: 9,
        emitter_category: Some(EmitterCategory::LargeAircraft),
        callsign: Some("UAL1439".to_owned()),
        traffic_alert,
    }
}

#[test]
fn connext_traffic_record_preserves_target_kinematics_and_high_rate_cadence()
-> Result<(), Box<dyn Error>> {
    let target = sample_traffic_target(true);
    let rec = encode_traffic_record(
        0xA8_6D90,
        Some("N642SP"),
        40.6925,
        -74.1687,
        2500,
        &[target],
    );
    let mut ctl = ConnextIngestor::new();
    let batch = ctl.ingest(&rec, 100);
    let mut decoded_target = None;
    for ev in batch.events {
        if let ConnextEvent::Traffic { targets, .. } = ev {
            decoded_target = targets.into_iter().next();
        }
    }
    let dt = decoded_target.ok_or("missing decoded traffic target")?;
    assert_eq!(
        (dt.address, dt.callsign.as_deref(), dt.ground_speed_kt),
        (0xA1_2345, Some("UAL1439"), Some(195.0))
    );
    assert!(dt.vertical_speed_fpm.is_some() && dt.track_true_deg.is_some() && dt.traffic_alert);

    let mut frame = sample_telemetry_frame();
    frame.traffic = vec![sample_traffic_target(false)];
    let mut server = PanelBridgeServer::bind(PanelBridgeConfig {
        tcp_bind: Some("127.0.0.1:0".parse()?),
        auth_mode: DeviceAuthMode::OpenSimulator,
        ..PanelBridgeConfig::default()
    })?;
    let mut client = TcpStream::connect(server.local_tcp_addr().ok_or("missing tcp addr")?)?;
    client.set_nonblocking(true)?;
    let (mut ctl, mut ahrs_cnt, mut gnss_cnt) = (ConnextIngestor::new(), 0usize, 0usize);
    for step_idx in 0..25_u64 {
        let now_ms = step_idx.saturating_mul(20);
        let _ = server.step(now_ms, &frame);
        let mut rx_buf = [0u8; 8192];
        while let Ok(n) = client.read(&mut rx_buf) {
            if n == 0 {
                break;
            }
            let b = ctl.ingest(rx_buf.get(..n).unwrap_or(&[]), now_ms);
            for ev in b.events {
                if matches!(ev, ConnextEvent::Attitude(_)) {
                    ahrs_cnt = ahrs_cnt.wrapping_add(1);
                } else if matches!(ev, ConnextEvent::Position(_)) {
                    gnss_cnt = gnss_cnt.wrapping_add(1);
                }
            }
            for w in b.writes {
                client.write_all(&w)?;
            }
        }
        thread::sleep(Duration::from_millis(2));
    }
    assert!(
        ahrs_cnt >= 10 && gnss_cnt >= 5,
        "ahrs={ahrs_cnt} gnss={gnss_cnt}"
    );
    Ok(())
}

fn drain_gdl90_ahrs_count(sock: &std::net::UdpSocket) -> usize {
    use flightdeck_link::gdl90::{Gdl90Decoder, Gdl90Message};

    let mut dec = Gdl90Decoder::new();
    let mut buf = [0u8; 4096];
    let mut ahrs_count = 0usize;
    while let Ok((n, _)) = sock.recv_from(&mut buf) {
        for msg in dec.ingest(buf.get(..n).unwrap_or(&[])) {
            if matches!(msg, Gdl90Message::Ahrs(_)) {
                ahrs_count = ahrs_count.wrapping_add(1);
            }
        }
    }
    ahrs_count
}

fn pump_jittered_connext_window(
    server: &mut PanelBridgeServer,
    tcp: &mut TcpStream,
    ctl: &mut ConnextIngestor,
    frame: &flightdeck_link::panel_bridge::PanelTelemetryFrame,
) -> Result<(usize, usize), Box<dyn Error>> {
    let intervals_ms = [15_u64, 17, 16, 15, 18, 16];
    let mut t_ms = 500_u64;
    let (mut connext_ahrs, mut connext_pos) = (0usize, 0usize);
    let mut rx_buf = [0u8; 8192];
    for step_idx in 0..60_usize {
        let step_ms = intervals_ms.get(step_idx % intervals_ms.len()).copied().unwrap_or(16);
        t_ms = t_ms.saturating_add(step_ms);
        let _ = server.step(t_ms, frame);
        loop {
            match tcp.read(&mut rx_buf) {
                Ok(0) => break,
                Ok(n) => {
                    let batch = ctl.ingest(rx_buf.get(..n).unwrap_or(&[]), t_ms);
                    for ev in batch.events {
                        match ev {
                            ConnextEvent::Attitude(_) => connext_ahrs = connext_ahrs.wrapping_add(1),
                            ConnextEvent::Position(_) => connext_pos = connext_pos.wrapping_add(1),
                            _ => {}
                        }
                    }
                    for w in batch.writes {
                        tcp.write_all(&w)?;
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(err) => return Err(err.into()),
            }
        }
        thread::sleep(Duration::from_millis(1));
    }
    Ok((connext_ahrs, connext_pos))
}

#[test]
fn panel_bridge_60hz_jitter_never_aliases_and_throttles_duplicate_connext_gdl90()
-> Result<(), Box<dyn Error>> {
    let connext_gdl_rx = std::net::UdpSocket::bind("127.0.0.1:0")?;
    connext_gdl_rx.set_nonblocking(true)?;
    let ff_gdl_rx = std::net::UdpSocket::bind("127.0.0.1:0")?;
    ff_gdl_rx.set_nonblocking(true)?;
    let connext_gdl_port = connext_gdl_rx.local_addr()?.port();
    let ff_addr = ff_gdl_rx.local_addr()?;

    let mut cfg = PanelBridgeConfig::lan_default();
    cfg.tcp_bind = Some("127.0.0.1:0".parse()?);
    cfg.auto_gdl90_port = Some(connext_gdl_port);
    cfg.gdl90_targets = Vec::new();
    cfg.discovery_targets = Vec::new();
    cfg.foreflight_discovery_bind = Some("127.0.0.1:0".parse()?);
    let mut server = PanelBridgeServer::bind(cfg)?;
    let tcp_addr = server.local_tcp_addr().ok_or("missing tcp addr")?;
    let ff_disc_addr = server
        .local_foreflight_discovery_addr()
        .ok_or("missing ff discovery addr")?;

    let mut tcp = TcpStream::connect(tcp_addr)?;
    tcp.set_nonblocking(true)?;
    let mut ctl = ConnextIngestor::new();
    let ff_beacon = format!("{{\"App\":\"ForeFlight\",\"GDL90\":{{\"port\":{}}}}}", ff_addr.port());
    ff_gdl_rx.send_to(ff_beacon.as_bytes(), ff_disc_addr)?;

    let frame = sample_telemetry_frame();
    for tick in 0..10_u64 {
        let now_ms = tick.saturating_mul(20);
        let _ = server.step(now_ms, &frame);
        let mut ignored = false;
        super::step_tcp_client(&mut tcp, &mut ctl, now_ms, &mut ignored)?;
        if ctl.authenticated() {
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }
    assert!(ctl.authenticated());
    let _ = drain_gdl90_ahrs_count(&connext_gdl_rx);
    let _ = drain_gdl90_ahrs_count(&ff_gdl_rx);

    let (connext_ahrs, connext_pos) =
        pump_jittered_connext_window(&mut server, &mut tcp, &mut ctl, &frame)?;
    let connext_udp_ahrs = drain_gdl90_ahrs_count(&connext_gdl_rx);
    let ff_udp_ahrs = drain_gdl90_ahrs_count(&ff_gdl_rx);
    assert!(
        connext_ahrs >= 55 && connext_pos >= 55,
        "expected ~60 Hz Connext AHRS+GNSS: ahrs={connext_ahrs}, pos={connext_pos}"
    );
    assert!(
        connext_udp_ahrs <= 12,
        "expected Connext client duplicate GDL-90 AHRS throttled to <=12 Hz: {connext_udp_ahrs}"
    );
    assert!(
        ff_udp_ahrs >= 55,
        "expected full ~60 Hz ForeFlight GDL-90 stream: {ff_udp_ahrs}"
    );
    Ok(())
}
