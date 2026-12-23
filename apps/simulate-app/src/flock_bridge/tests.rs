//! Tests of the flock bridge's command handling and of who may call it.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use super::http::{MAX_REQUEST_BYTES, check_caller, parse_request};
use super::{Bridge, perspective_in};
use sim_flock::Perspective;

fn json(body: &str) -> serde_json::Value {
    serde_json::from_str(body).unwrap()
}

/// Sends `raw` to a bridge over a real socket and returns the whole answer.
fn exchange(raw: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    client.write_all(raw.as_bytes()).unwrap();
    client.shutdown(std::net::Shutdown::Write).unwrap();
    let (mut server, _) = listener.accept().unwrap();
    Bridge::new(100).unwrap().serve(&mut server).unwrap();
    drop(server);
    let mut answer = String::new();
    client.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn a_command_returns_its_events_and_a_blue_snapshot() {
    let raw = r#"{"command":{"cmd":"transfer_fraction","from_cohort":0,"to_cohort":1,"fraction":0.35,"criteria":{"mode":"highest_battery"}},"steps":5,"perspective":"blue"}"#;
    let reply = Bridge::new(200).unwrap().command(raw);
    assert_eq!(reply.status, "200 OK");
    let parsed = json(&reply.body);
    assert_eq!(parsed["snapshot"]["perspective"], "blue");
    assert_eq!(parsed["snapshot"]["step_index"], 5);
    assert_eq!(parsed["events"].as_array().unwrap().len(), 1);
    assert!(parsed.get("clip").is_none());
}

#[test]
fn bad_commands_get_an_error_status_and_valid_json() {
    let mut bridge = Bridge::new(100).unwrap();
    let garbled = bridge.command(r#"{"cmd":"no \"such\" command"}"#);
    assert_eq!(garbled.status, "400 Bad Request");
    assert!(json(&garbled.body)["error"].is_string());
    let unknown = bridge.command(
        r#"{"cmd":"transfer_fraction","from_cohort":0,"to_cohort":99,"fraction":0.1,"criteria":{"mode":"highest_battery"}}"#,
    );
    assert_eq!(unknown.status, "422 Unprocessable Content");
    assert_eq!(json(&unknown.body)["error"], "unknown cohort 99");
    assert_eq!(
        bridge.step("{\"steps\":\"many\"}").status,
        "400 Bad Request"
    );
    assert_eq!(bridge.step("").status, "200 OK");
}

#[test]
fn a_clip_request_cannot_choose_where_files_go() {
    let bridge = Bridge::new(100).unwrap();
    let reply = bridge.key_clip(r#"{"clip_id":"a","out_dir":"/etc"}"#);
    assert_eq!(reply.status, "400 Bad Request");
    assert!(reply.body.contains("out_dir"));
}

#[test]
fn only_this_machine_may_call() {
    let from = |origin: &str, host: &str| {
        let raw = format!("GET /health HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\n\r\n");
        check_caller(&parse_request(raw.as_bytes()).unwrap()).is_ok()
    };
    assert!(from("http://localhost:5173", "127.0.0.1:17420"));
    assert!(from("http://127.0.0.1:8080", "localhost:17420"));
    assert!(from("http://[::1]:8080", "[::1]:17420"));
    for origin in [
        "https://example.com",
        "null",
        "http://localhost.example.com",
        "http://127.0.0.1.example.com",
        "http://127.0.0.1@example.com",
    ] {
        assert!(!from(origin, "127.0.0.1:17420"), "{origin}");
    }
    assert!(!from("http://localhost", "rebound.example.com:17420"));
}

#[test]
fn a_native_client_needs_no_origin_and_gets_no_cross_site_header() {
    let answer = exchange("GET /health HTTP/1.1\r\nHost: 127.0.0.1:17420\r\n\r\n");
    assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
    assert!(!answer.contains("Access-Control-Allow-Origin"));
}

#[test]
fn a_foreign_page_is_refused_and_a_local_one_may_read_the_reply() {
    let ask = |origin| {
        exchange(&format!(
            "POST /step HTTP/1.1\r\nHost: localhost\r\nOrigin: {origin}\r\nContent-Length: 2\r\n\r\n{{}}"
        ))
    };
    let foreign = ask("https://example.com");
    assert!(foreign.starts_with("HTTP/1.1 403"), "{foreign}");
    assert!(!foreign.contains("Access-Control-Allow-Origin"));
    let local = ask("http://localhost:3000");
    assert!(local.starts_with("HTTP/1.1 200"), "{local}");
    assert!(local.contains("Access-Control-Allow-Origin: http://localhost:3000"));
}

#[test]
fn broken_and_oversized_requests_are_answered_not_awaited() {
    let short = exchange("POST /step HTTP/1.1\r\nContent-Length: 50\r\n\r\n{}");
    assert!(short.starts_with("HTTP/1.1 400"), "{short}");
    let huge = exchange(&format!(
        "POST /step HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
        MAX_REQUEST_BYTES * 2
    ));
    assert!(huge.starts_with("HTTP/1.1 413"), "{huge}");
    let wrong = exchange("GET /step HTTP/1.1\r\n\r\n");
    assert!(wrong.starts_with("HTTP/1.1 405"), "{wrong}");
}

#[test]
fn perspectives_are_read_from_the_query() {
    assert_eq!(perspective_in("perspective=red"), Some(Perspective::Red));
    assert_eq!(
        perspective_in("foo=1&perspective=ground_truth"),
        Some(Perspective::GroundTruth)
    );
    assert_eq!(perspective_in(""), Some(Perspective::Blue));
    assert_eq!(perspective_in("perspective=purple"), None);
}
