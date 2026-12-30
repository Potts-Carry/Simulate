//! Tests for Connext multi-fragment (`0x04` -> `0x00`* -> `0x08`) reassembly,
//! stray-byte bounded framing, and proactive FPL file-type negotiation.

use flightdeck_link::connext::auth::{
    ConnextAuthConfig, FPL_CAPABILITY_BODY, encode_capability_record,
};
use flightdeck_link::connext::{
    ConnextEvent, ConnextIngestor, encode_control_record, encode_data_record,
};

fn make_traffic_slot(
    icao: u32,
    lat_deg: f64,
    lon_deg: f64,
    alt_ft: i32,
    callsign: &str,
) -> [u8; 31] {
    let mut slot = [0u8; 31];
    let icao_le = icao.to_le_bytes();
    slot[0] = 0x00;
    slot[1] = icao_le[0];
    slot[2] = icao_le[1];
    slot[3] = icao_le[2];
    let lat_raw = ((lat_deg / 180.0) * 8_388_608.0).round() as i32;
    let lon_raw = ((lon_deg / 180.0) * 8_388_608.0).round() as i32;
    slot[4..7].copy_from_slice(&lat_raw.to_le_bytes()[0..3]);
    slot[7..10].copy_from_slice(&lon_raw.to_le_bytes()[0..3]);
    let alt_code = ((alt_ft + 1_000) / 25) as u16;
    slot[10] = (alt_code & 0x00ff) as u8;
    slot[11] = 0xD0 | (((alt_code >> 8) & 0x0f) as u8);
    slot[13] = 180;
    slot[16] = 64;
    slot[17] = 3;
    let cs = format!("{callsign:<8}");
    slot[18..26].copy_from_slice(&cs.as_bytes()[0..8]);
    slot[29] = 0xff;
    slot[30] = 0xff;
    slot
}

#[test]
fn fragmented_traffic_440_plus_491_reassembles_and_preserves_following_fpn() {
    // Mirrors Flight Stream 210 capture 1785471746 frames 499 (0x04, body=440) + 502 (0x08, body=491)
    // = 931 bytes = 1 header byte + 30 * 31-byte slots, with slot 14 straddling the fragment boundary.
    let mut full = Vec::with_capacity(1 + 30 * 31);
    full.push(0x00);
    let mut own = [0u8; 31];
    own[0..3].copy_from_slice(&[0xB0, 0x99, 0xAD]);
    own[6] = 0xB7;
    own[17..25].copy_from_slice(b"N9758H  ");
    full.extend_from_slice(&own);
    for idx in 1..30_u32 {
        let cs = if idx == 14 {
            "STRAD14".to_owned()
        } else {
            format!("TGT{idx:03}")
        };
        let slot = make_traffic_slot(
            0xA0_0000 + idx,
            40.6 + (idx as f64) * 0.01,
            -74.2 - (idx as f64) * 0.01,
            3_000 + (idx as i32) * 100,
            &cs,
        );
        full.extend_from_slice(&slot);
    }
    assert_eq!(full.len(), 931);

    let first_frag = encode_data_record(0x04, 0x02, 0x30, 0x0000, &full[..440]);
    let mut stream = first_frag;
    // Second fragment followed immediately by svc 0x10 and svc 0x50 FPN/RP.
    stream.extend_from_slice(&encode_data_record(0x08, 0x02, 0x30, 0x0000, &full[440..]));
    stream.extend_from_slice(&encode_data_record(
        0x0c,
        0x00,
        0x10,
        0x0000,
        b"\xf3\x062.91\0SN123\0Flight Stream 210\0PN\0\0",
    ));
    stream.extend_from_slice(&encode_data_record(
        0x0c,
        0x02,
        0x50,
        0x1000,
        b"FPN/RP:F:KEWR,N40415W074101:F:SBJ,N40350W074445",
    ));

    let mut ctl = ConnextIngestor::new();
    let batch = ctl.ingest(&stream, 1_000);

    let traffic_count = batch
        .events
        .iter()
        .find_map(|ev| match ev {
            ConnextEvent::Traffic { targets, .. } => Some(targets),
            _ => None,
        })
        .expect("missing reassembled traffic event");
    assert_eq!(traffic_count.len(), 29);
    assert!(
        traffic_count
            .iter()
            .any(|t| t.callsign.as_deref() == Some("STRAD14"))
    );
    assert!(
        batch
            .events
            .iter()
            .any(|ev| matches!(ev, ConnextEvent::DeviceInfo(f) if f.get(2).map(String::as_str) == Some("Flight Stream 210")))
    );
    let route = batch
        .events
        .iter()
        .find_map(|ev| match ev {
            ConnextEvent::Route(wps) => Some(wps),
            _ => None,
        })
        .expect("missing FPN/RP after 0x08 continuation");
    assert_eq!(route.len(), 2);
    assert_eq!(route[0].ident, "KEWR");
    assert_eq!(route[1].ident, "SBJ");
}

#[test]
fn stray_marker_with_huge_length_never_stalls_subsequent_fpn() {
    // Reproduces the 55,552-byte (0xD900 LE) stall observed in capture 1785472135.
    let mut bytes = vec![0x01, 0x00, 0xD9, 0x0C, 0x02, 0x30, 0x00, 0x00];
    bytes.extend_from_slice(&encode_data_record(
        0x0c,
        0x02,
        0x50,
        0x1000,
        b"FPN/RP:F:KISP,N40477W073060:F:KMTP,N41046W071552",
    ));
    let mut ctl = ConnextIngestor::new();
    let batch = ctl.ingest(&bytes, 2_000);
    let route = batch
        .events
        .iter()
        .find_map(|ev| match ev {
            ConnextEvent::Route(wps) => Some(wps),
            _ => None,
        })
        .expect("stray huge length stalled subsequent FPN/RP");
    assert_eq!(route.len(), 2);
    assert_eq!(ctl.route_rx_count(), 1);
}

#[test]
fn multi_fragment_long_fpn_route_reassembles_all_waypoints() {
    let mut fpn = String::from("FPN/RP");
    for idx in 0..30_u32 {
        let lat = 40000 + idx * 10;
        let lon = 74000 + idx * 10;
        fpn.push_str(&format!(":F:WP{idx:02},N{lat:05}W0{lon:05}"));
    }
    assert!(fpn.len() > 600);
    let raw = fpn.as_bytes();
    let mut stream = encode_data_record(0x04, 0x02, 0x50, 0x1000, &raw[..220]);
    stream.extend_from_slice(&encode_data_record(
        0x00,
        0x02,
        0x50,
        0x1000,
        &raw[220..440],
    ));
    stream.extend_from_slice(&encode_data_record(0x08, 0x02, 0x50, 0x1000, &raw[440..]));

    let mut ctl = ConnextIngestor::new();
    let batch = ctl.ingest(&stream, 3_000);
    let route = batch
        .events
        .iter()
        .find_map(|ev| match ev {
            ConnextEvent::Route(wps) => Some(wps),
            _ => None,
        })
        .expect("missing reassembled multi-fragment FPN/RP");
    assert_eq!(route.len(), 30);
    assert_eq!(route[0].ident, "WP00");
    assert_eq!(route[29].ident, "WP29");
}

#[test]
fn proactive_fpl_filetype_negotiation_sent_on_post_registration_control_ack() {
    use flightdeck_link::connext::auth::{DEVICE_COUNTER_BODY, GREETING_BODY};

    let seed = [0x42u8; 48];
    let challenge = [0x11u8; 16];
    let cfg = ConnextAuthConfig {
        key_slot: 9,
        digest_seed: seed,
        authorization_blob: vec![0x77; 16],
    };
    let mut ctl = ConnextIngestor::new();
    ctl.set_auth_config(Some(cfg.clone()));

    let _ = ctl.ingest(&encode_control_record(GREETING_BODY), 0);
    let _ = ctl.ingest(&encode_control_record(DEVICE_COUNTER_BODY), 20);
    let resp_batch = ctl.ingest(
        &encode_data_record(0x0c, 0x02, 0x00, 0x0000, &challenge),
        40,
    );
    let resp_bytes = resp_batch
        .writes
        .first()
        .expect("missing challenge response");
    let nonce: [u8; 16] = resp_bytes[28..44].try_into().expect("nonce slice");
    let accept = cfg.digest(&nonce);
    let _ = ctl.ingest(&encode_data_record(0x0c, 0x04, 0x00, 0x0000, &accept), 60);
    let _ = ctl.ingest(&encode_capability_record(), 80);
    assert!(ctl.authenticated());

    // Trigger service registration with svc 0x10 ONLY (no svc 0x50 src 0x00 yet).
    let _ = ctl.ingest(
        &encode_data_record(0x0c, 0x00, 0x10, 0x0000, b"\xf3\x062.91\0SN\0FS210\0PN\0\0"),
        100,
    );
    assert!(ctl.registration_sent());

    // Emit a post-registration control ack (>= 16 bytes) WITHOUT any svc=0x50 src=0x00 record.
    let ack = encode_control_record(&[0x00; 24]);
    let batch = ctl.ingest(&ack, 500);
    let expected = encode_data_record(0x0c, 0x00, 0x50, 0x1000, FPL_CAPABILITY_BODY);
    assert!(
        batch.writes.contains(&expected),
        "expected proactive FPL_CAPABILITY_BODY write on post-registration control ack"
    );

    // Repeating control ack or receiving capability record must not send duplicate negotiation.
    let repeat = ctl.ingest(&ack, 600);
    assert!(!repeat.writes.contains(&expected));
}

#[test]
fn orphan_final_fragment_and_src10_diagnostic_are_handled_safely() {
    let mut stream = encode_data_record(0x08, 0x02, 0x30, 0x0000, &[0xAA; 32]);
    stream.extend_from_slice(&encode_data_record(
        0x0c,
        0x10,
        0x50,
        0x1000,
        b"FPN/RP:OF:SBJ,N40350W074445",
    ));
    let mut ctl = ConnextIngestor::new();
    let batch = ctl.ingest(&stream, 4_000);
    assert!(
        batch
            .events
            .iter()
            .any(|ev| matches!(ev, ConnextEvent::ActiveLeg(_)))
    );
    assert_eq!(ctl.stats().last_fpn_raw, "FPN/RP:OF:SBJ,N40350W074445");
}

#[test]
fn fragmented_fisb_uplink_svc30_src10_emits_432b_frames_not_traffic() {
    let mut payload = Vec::with_capacity(1 + 2 * 432);
    payload.push(0x02);
    let mut frame1 = vec![0x11_u8; 432];
    frame1[0] = 0x3A;
    let mut frame2 = vec![0x22_u8; 432];
    frame2[0] = 0x3B;
    payload.extend_from_slice(&frame1);
    payload.extend_from_slice(&frame2);

    let mut stream = encode_data_record(0x04, 0x10, 0x30, 0x0000, &payload[..440]);
    stream.extend_from_slice(&encode_data_record(
        0x08,
        0x10,
        0x30,
        0x0000,
        &payload[440..],
    ));

    let mut ctl = ConnextIngestor::new();
    let batch = ctl.ingest(&stream, 5_000);
    let uplinks: Vec<&[u8]> = batch
        .events
        .iter()
        .filter_map(|ev| match ev {
            ConnextEvent::FisBUplink(u) => Some(u.as_slice()),
            _ => None,
        })
        .collect();
    assert_eq!(uplinks.len(), 2);
    assert_eq!(uplinks[0].len(), 432);
    assert_eq!(uplinks[0][0], 0x3A);
    assert_eq!(uplinks[1][0], 0x3B);
    assert!(
        !batch
            .events
            .iter()
            .any(|ev| matches!(ev, ConnextEvent::Traffic { .. })),
        "FIS-B uplink src=0x10 must never be decoded as traffic"
    );
    assert_eq!(ctl.stats().traffic_rx_count, 0);
}

#[test]
fn service_registration_subscribes_to_1003_and_2202() {
    let [_, reg] = flightdeck_link::connext::auth::encode_service_registration();
    assert!(
        reg.windows(4).any(|w| w == [0x03, 0x10, 0x00, 0x00]),
        "missing 0x1003 subscription"
    );
    assert!(
        reg.windows(4).any(|w| w == [0x02, 0x22, 0x00, 0x00]),
        "missing 0x2202 subscription"
    );
}

#[test]
fn decodes_live_gtn650_direct_to_double_dot_and_loaded_approach() {
    use flightdeck_link::connext::plan::decode_fpn_route;

    let dto_named = decode_fpn_route(b"FPN/RP:ON:N40347W074442..SBJ,N40350W074445");
    assert_eq!(dto_named.waypoints.len(), 2);
    assert_eq!(dto_named.waypoints[0].ident, "P.POS");
    assert!(dto_named.waypoints[0].has_coords);
    assert!((dto_named.waypoints[0].latitude_deg - 40.5783).abs() < 0.01);
    assert_eq!(dto_named.waypoints[1].ident, "SBJ");
    assert!(dto_named.waypoints[1].has_coords);

    let dto_coord = decode_fpn_route(b"FPN/RP:ON:N40347W074442..N40404W073308");
    assert_eq!(dto_coord.waypoints.len(), 2);
    assert_eq!(dto_coord.waypoints[0].ident, "P.POS");
    assert_eq!(dto_coord.waypoints[1].ident, "N4040W07331");
    assert!(dto_coord.waypoints[1].has_coords);
    assert!((dto_coord.waypoints[1].latitude_deg - 40.6733).abs() < 0.01);

    let approach = decode_fpn_route(
        b"FPN/RP:F:N40,N40340W074588:F:SBJ,N40350W074445:F:N40404W073308:AA:N51:AP:R04",
    );
    assert_eq!(approach.waypoints.len(), 4);
    assert_eq!(approach.waypoints[0].ident, "N40");
    assert_eq!(approach.waypoints[1].ident, "SBJ");
    assert_eq!(approach.waypoints[2].ident, "N4040W07331");
    assert_eq!(approach.waypoints[3].ident, "N51");
    assert!(!approach.waypoints[3].has_coords);
    assert_eq!(approach.approach_tag.as_deref(), Some("R04"));

    let cleared = decode_fpn_route(b"FPN/RP");
    assert!(cleared.waypoints.is_empty());
    assert_eq!(cleared.approach_tag, None);
}
