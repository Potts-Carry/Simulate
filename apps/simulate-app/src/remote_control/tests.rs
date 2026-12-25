use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use super::protocol::{CameraModeWire, RemoteCommand, RemoteTelemetry};
use super::safety::{
    AuthorityState, MAX_REMOTE_CLIMB_SPEED_M_S, MAX_REMOTE_HORIZ_SPEED_M_S,
    MAX_REMOTE_YAW_RATE_RAD_S, RemoteActionOutput, RemoteSafety,
};
use super::server::{RemoteControlServer, wait_on_client};
use crate::controls::{
    GIMBAL_MAX_PITCH_RATE_RPS, GIMBAL_MAX_YAW_RATE_RPS, GIMBAL_PAN_LIMIT_RAD, GIMBAL_TILT_MAX_RAD,
    GIMBAL_TILT_MIN_RAD, X500CameraMode,
};

#[test]
fn remote_commands_round_trip_json_lines() {
    let cases = [
        RemoteCommand::Engage,
        RemoteCommand::Release,
        RemoteCommand::Heartbeat,
        RemoteCommand::VelocityNed {
            vn: 3.5,
            ve: -2.0,
            vd: 1.0,
            yaw_rate: 0.4,
        },
        RemoteCommand::PositionHold,
        RemoteCommand::Yaw { yaw_rate: -0.6 },
        RemoteCommand::Arm,
        RemoteCommand::Disarm,
        RemoteCommand::Takeoff { alt_agl_m: 12.0 },
        RemoteCommand::Land,
        RemoteCommand::GimbalRate {
            pitch_rate_rps: 0.25,
            yaw_rate_rps: -0.5,
        },
        RemoteCommand::GimbalPoint {
            pan_rad: 0.7,
            tilt_rad: -0.4,
        },
        RemoteCommand::GimbalRecenter,
        RemoteCommand::CameraZoomIn,
        RemoteCommand::CameraZoomOut,
        RemoteCommand::CameraZoomSet { detent: 2 },
        RemoteCommand::CameraMode {
            mode: CameraModeWire::Gimbal,
        },
    ];
    for cmd in cases {
        let line = cmd.to_json_line();
        assert_eq!(RemoteCommand::from_json_line(&line), Some(cmd), "{line}");
    }
    assert_eq!(RemoteCommand::from_json_line("not json\n"), None);
    assert_eq!(
        RemoteCommand::from_json_line("{\"cmd\":\"unknown\"}\n"),
        None
    );
}

#[test]
fn safety_sanitizes_and_clamps_flight_commands() {
    let mut safety = RemoteSafety::new(Duration::from_millis(200));
    let t0 = Instant::now();
    assert_eq!(safety.state(), AuthorityState::Local);
    assert_eq!(
        safety.ingest(
            RemoteCommand::VelocityNed {
                vn: 2.0,
                ve: 0.0,
                vd: 0.0,
                yaw_rate: 0.0,
            },
            t0
        ),
        None
    );
    assert_eq!(
        safety.ingest(RemoteCommand::Engage, t0),
        Some(RemoteActionOutput::NeutralHover)
    );
    assert_eq!(
        safety.ingest(
            RemoteCommand::VelocityNed {
                vn: 100.0,
                ve: f32::NAN,
                vd: -50.0,
                yaw_rate: f32::INFINITY,
            },
            t0 + Duration::from_millis(20),
        ),
        Some(RemoteActionOutput::VelocityNed {
            vel_ned_m_s: [MAX_REMOTE_HORIZ_SPEED_M_S, 0.0, -MAX_REMOTE_CLIMB_SPEED_M_S],
            yaw_rate_rad_s: 0.0,
        })
    );
    assert_eq!(
        safety.ingest(
            RemoteCommand::Yaw { yaw_rate: 9.0 },
            t0 + Duration::from_millis(40)
        ),
        Some(RemoteActionOutput::VelocityNed {
            vel_ned_m_s: [0.0, 0.0, 0.0],
            yaw_rate_rad_s: MAX_REMOTE_YAW_RATE_RAD_S,
        })
    );
}

#[test]
fn safety_clamps_gimbal_rate_and_pointing_commands() {
    let mut safety = RemoteSafety::new(Duration::from_millis(200));
    let t0 = Instant::now();
    assert_eq!(
        safety.ingest(RemoteCommand::Engage, t0),
        Some(RemoteActionOutput::NeutralHover)
    );
    assert_eq!(
        safety.ingest(
            RemoteCommand::GimbalRate {
                pitch_rate_rps: 10.0,
                yaw_rate_rps: -10.0,
            },
            t0 + Duration::from_millis(60),
        ),
        Some(RemoteActionOutput::GimbalRate {
            pitch_rate_rps: GIMBAL_MAX_PITCH_RATE_RPS,
            yaw_rate_rps: -GIMBAL_MAX_YAW_RATE_RPS,
        })
    );
    assert_eq!(
        safety.ingest(
            RemoteCommand::GimbalPoint {
                pan_rad: 9.0,
                tilt_rad: 9.0,
            },
            t0 + Duration::from_millis(70),
        ),
        Some(RemoteActionOutput::GimbalPoint {
            pan_rad: GIMBAL_PAN_LIMIT_RAD,
            tilt_rad: GIMBAL_TILT_MAX_RAD,
        })
    );
    assert_eq!(
        safety.ingest(
            RemoteCommand::GimbalPoint {
                pan_rad: 0.0,
                tilt_rad: -9.0,
            },
            t0 + Duration::from_millis(75),
        ),
        Some(RemoteActionOutput::GimbalPoint {
            pan_rad: 0.0,
            tilt_rad: GIMBAL_TILT_MIN_RAD,
        })
    );
}

#[test]
fn safety_enforces_operator_takeover_and_link_loss_neutral_handover() {
    let mut safety = RemoteSafety::new(Duration::from_millis(200));
    let t0 = Instant::now();
    assert_eq!(
        safety.ingest(RemoteCommand::Engage, t0),
        Some(RemoteActionOutput::NeutralHover)
    );
    assert_eq!(
        safety.on_operator_input(false),
        Some(RemoteActionOutput::NeutralHover)
    );
    assert_eq!(safety.state(), AuthorityState::HandoverWaitNeutral);
    assert_eq!(safety.active_gimbal_rate(), (0.0, 0.0));
    assert_eq!(safety.active_velocity_ned(), None);
    assert_eq!(
        safety.ingest(RemoteCommand::Engage, t0 + Duration::from_millis(80)),
        None
    );
    safety.tick_operator_neutral(true);
    assert_eq!(safety.state(), AuthorityState::Local);

    let t1 = t0 + Duration::from_millis(100);
    assert_eq!(
        safety.ingest(RemoteCommand::Engage, t1),
        Some(RemoteActionOutput::NeutralHover)
    );
    let _ = safety.ingest(
        RemoteCommand::GimbalRate {
            pitch_rate_rps: 0.5,
            yaw_rate_rps: 0.5,
        },
        t1,
    );
    assert_eq!(safety.poll_link_loss(t1 + Duration::from_millis(100)), None);
    assert_eq!(
        safety.poll_link_loss(t1 + Duration::from_millis(250)),
        Some(RemoteActionOutput::NeutralHover)
    );
    assert_eq!(safety.state(), AuthorityState::LinkLoss);
    assert_eq!(safety.active_gimbal_rate(), (0.0, 0.0));
    assert_eq!(safety.active_velocity_ned(), None);

    assert_eq!(
        safety.ingest(RemoteCommand::Engage, t1 + Duration::from_millis(300)),
        Some(RemoteActionOutput::NeutralHover)
    );
    assert_eq!(
        safety.ingest(
            RemoteCommand::CameraMode {
                mode: CameraModeWire::Gimbal,
            },
            t1 + Duration::from_millis(310)
        ),
        Some(RemoteActionOutput::CameraMode(X500CameraMode::Gimbal))
    );
}

fn telemetry() -> RemoteTelemetry {
    RemoteTelemetry {
        sim_time_s: 12.5,
        armed: true,
        authority: "remote".to_owned(),
        lat_deg: 39.1,
        lon_deg: -75.5,
        alt_m: 120.0,
        vel_ned_m_s: [1.0, 2.0, -0.5],
        heading_rad: 0.25,
        gimbal_pan_rad: 0.3,
        gimbal_tilt_rad: -0.2,
        gimbal_zoom_detent: 1,
        gimbal_zoom_factor: 2.0,
        camera_mode: "gimbal".to_owned(),
    }
}

#[test]
fn tcp_and_udp_server_round_trip_commands_and_telemetry() {
    let server = RemoteControlServer::bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let tcp_addr = server.tcp_addr();
    let udp_addr = server.udp_addr();

    let mut tcp_client = TcpStream::connect(tcp_addr).unwrap();
    tcp_client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    tcp_client
        .write_all(RemoteCommand::Engage.to_json_line().as_bytes())
        .unwrap();
    tcp_client
        .write_all(RemoteCommand::CameraZoomIn.to_json_line().as_bytes())
        .unwrap();

    let udp_client = UdpSocket::bind("127.0.0.1:0").unwrap();
    udp_client
        .send_to(
            RemoteCommand::GimbalRecenter.to_json_line().as_bytes(),
            udp_addr,
        )
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut got = Vec::new();
    while got.len() < 3 {
        got.extend(server.drain_commands());
        assert!(Instant::now() < deadline, "timed out waiting for {got:?}");
        thread::sleep(Duration::from_millis(5));
    }
    assert!(got.contains(&RemoteCommand::Engage));
    assert!(got.contains(&RemoteCommand::CameraZoomIn));
    assert!(got.contains(&RemoteCommand::GimbalRecenter));

    server.broadcast_telemetry(&telemetry());

    let mut line = String::new();
    let mut reader = BufReader::new(tcp_client);
    let n = reader.read_line(&mut line).unwrap();
    assert!(n > 0);
    assert!(line.contains("\"authority\":\"remote\""), "{line}");
    assert!(line.contains("\"gimbal_zoom_factor\":2.0"), "{line}");
}

/// A reader that does not wait keeps a processor core busy for each client.
#[test]
fn a_look_for_commands_waits_while_the_client_sends_none() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (mut stream, _) = listener.accept().unwrap();
    // As Windows hands over a stream from the non-blocking listener of the server.
    stream.set_nonblocking(true).unwrap();
    wait_on_client(&stream).unwrap();
    let start = Instant::now();
    assert!(stream.read(&mut [0; 8]).is_err());
    let waited = start.elapsed();
    assert!(waited > Duration::from_millis(50), "{waited:?}");
    drop(client);
}

#[test]
fn a_udp_client_that_goes_does_not_stop_the_commands_of_the_next() {
    let server = RemoteControlServer::bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    for command in [RemoteCommand::Engage, RemoteCommand::Release] {
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        let line = command.to_json_line();
        client.send_to(line.as_bytes(), server.udp_addr()).unwrap();
        while !server.drain_commands().contains(&command) {
            assert!(Instant::now() < deadline, "{command:?} did not arrive");
            thread::sleep(Duration::from_millis(5));
        }
        drop(client);
        for _ in 0..5 {
            server.broadcast_telemetry(&telemetry());
            thread::sleep(Duration::from_millis(10));
        }
    }
}
