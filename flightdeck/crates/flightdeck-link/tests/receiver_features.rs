//! Receiver decisions from advertisements and validated payloads.
use flightdeck_link::connext::{
    ConnextIngestor, auth, encode_ahrs_record, encode_control_record, encode_data_record,
};
use serde_json::{Value, json};

fn record(id: u16, body: &[u8]) -> Vec<u8> {
    let [src, svc] = id.to_le_bytes();
    encode_data_record(12, src, svc, 0, body)
}
fn handshake(extra: u16) -> Vec<u8> {
    let mut b = encode_control_record(auth::GREETING_BODY);
    b.extend(encode_control_record(auth::DEVICE_COUNTER_BODY));
    let body = [
        0x1000, 0x1009, 0x2000, 0x2100, 0x2200, 0x2201, 0x3002, extra,
    ]
    .into_iter()
    .flat_map(|id| u32::from(id).to_le_bytes())
    .collect::<Vec<_>>();
    b.extend(record(0, &body));
    b
}
fn at(d: &ConnextIngestor, t: u64, path: &str) -> Value {
    d.gps_status(t).pointer(path).cloned().unwrap_or_default()
}
#[test]
fn only_poll_advertised_inventory_on_open_and_change() {
    let mut d = ConnextIngestor::new();
    let poll = encode_control_record(&[0, 0, 0, 0, 1, 6, 16, 0, 0]);
    for extra in [0x3010, 0x1006, 0x1006] {
        d.reset();
        let wanted = usize::from(extra == 0x1006);
        let writes = d.ingest(&handshake(extra), 10).writes;
        assert_eq!(writes.iter().filter(|b| **b == poll).count(), wanted);
        let _ = d.ingest(&record(0x1000, b"\0\x003.2\0\0Unit\0"), 11);
        for (value, len, changed) in [
            (8, 34, false),
            (8, 34, false),
            (1, 3, true),
            (4, 34, true),
            (8, 34, true),
        ] {
            let writes = d.ingest(&record(0x1009, &vec![value; len]), 20).writes;
            let expected = if changed && wanted == 1 {
                vec![poll.clone()]
            } else {
                vec![]
            };
            assert_eq!(writes, expected);
        }
    }
}
#[test]
fn empty_unknown_and_corrupt_reports_cannot_refresh() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 10);
    for (id, body, key) in [
        (0x2201, vec![], "2201"),
        (0x2100, vec![0; 16], "2100"),
        (0x1006, vec![1; 48], "1006"),
        (0x2200, f32::NAN.to_le_bytes().to_vec(), "2200"),
        (
            0x2000,
            b"$GPGGA,120000,0000.0,N,00000.0,E,1,9,1,100,M,0,M,,*FF\r\n".to_vec(),
            "2000",
        ),
    ] {
        d.ingest(&record(id, &body), 500);
        assert_eq!(
            at(&d, 501, &format!("/features/{key}/state")),
            json!("silent"),
            "{key}"
        );
    }
    assert_eq!(at(&d, 501, "/features/2201/rejected"), json!(1));
    assert_eq!(at(&d, 501, "/features/2201/reason"), json!("Empty report"));
    assert_eq!(
        at(&d, 501, "/features/2201/detail"),
        json!("Waiting for data")
    );
    assert_eq!(
        at(&d, 10010, "/features/2201/detail"),
        json!("No data from panel")
    );
    assert_eq!(at(&d, 10010, "/features/3010/state"), json!("not_offered"));
}
#[test]
fn live_rate_age_expiry_and_reset() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    for t in [100, 300, 600] {
        d.ingest(&encode_ahrs_record(12., 0., 0.), t);
    }
    d.ingest(&record(0x2100, &[1; 8]), 650);
    assert_eq!(at(&d, 700, "/features/2100/age_ms"), json!(100));
    assert_eq!(at(&d, 700, "/features/2100/rate_hz"), json!(4.));
    assert_eq!(at(&d, 10599, "/features/2100/state"), json!("live"));
    assert_eq!(
        at(&d, 10600, "/features/2100/detail"),
        json!("No data from panel")
    );
    d.reset();
    d.ingest(&handshake(0x3010), 10601);
    assert_eq!(at(&d, 10602, "/features/2100/state"), json!("silent"));
    assert_eq!(at(&d, 10602, "/features/2100/rejected"), json!(0));
}
#[test]
fn inventory_chain_tracks_changes_without_guessing() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    d.ingest(&record(0x1000, b"\0\x007.8\0\0Unit\0"), 5);
    d.ingest(&record(0x1009, &[1; 34]), 10);
    for n in [3, 2, 5] {
        let mut body = vec![];
        let mut items = vec![];
        for i in 1..=n {
            let model = format!("Module {i}");
            let version = format!("{n}.{i}");
            items.push(format!("{model} {version}"));
            body.extend([1, 0, 7, 1]);
            body.extend(format!("{model:12}{version:8}").bytes());
        }
        d.ingest(&record(0x1006, &body), 20);
        assert_eq!(
            at(&d, 20, "/equipment"),
            json!(format!("Unit 7.8 → {}", items.join(" · ")))
        );
        d.ingest(&record(0x1009, &[n; 34]), 30);
        assert_eq!(
            at(&d, 31, "/equipment"),
            json!(format!("Unit 7.8 → {}", items.join(" · ")))
        );
    }
    d.reset();
    assert_eq!(at(&d, 50, "/equipment"), Value::Null);
}

#[test]
fn route_controls_hide_only_with_valid_negative_caps() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 100);
    assert_eq!(at(&d, 100, "/route_controls"), json!(false));
    d.ingest(&auth::encode_capability_record(), 200);
    assert_eq!(at(&d, 200, "/route_controls"), json!(true));
    d.ingest(&record(0, &[0; 22]), 300);
    assert_eq!(at(&d, 300, "/route_controls"), json!(true));
    assert_eq!(at(&d, 300, "/issues/Invalid capability list"), json!(1));
}
#[test]
fn invalid_identity_does_not_shift_private_fields_into_equipment() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    d.ingest(&record(0x1000, b"\0\x003.2\0\0\xff\0Part\0"), 10);
    assert!(d.device_fields().is_empty());
    assert_eq!(at(&d, 10, "/issues/Invalid panel information"), json!(1));
}
#[test]
fn no_live_fix_from_velocity_or_garbage() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    d.ingest(&record(0x2000, b"$PGRMV,0.1,0.2,0.3\r\n"), 100);
    assert_eq!(at(&d, 100, "/features/2000/state"), json!("silent"));
    d.ingest(&record(0x2000, b"???"), 200);
    assert_eq!(at(&d, 200, "/issues/Invalid GPS text"), json!(1));
}

#[test]
fn old_time_and_failed_fix_do_not_create_live_activity() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    d.ingest(&encode_ahrs_record(40., 0., 0.), 200);
    d.ingest(&encode_ahrs_record(90., 0., 0.), 100);
    assert_eq!(at(&d, 300, "/features/2100/age_ms"), json!(100));
    d.ingest(
        &record(
            0x2000,
            b"$GPGGA,120000,0000.0,N,00000.0,E,0,0,1,100,M,0,M,,\r\n",
        ),
        500,
    );
    assert_eq!(at(&d, 500, "/features/2000/state"), json!("silent"));
    assert_eq!(at(&d, 500, "/issues/Old report time"), json!(1));
}

#[test]
fn route_controls_survive_unknown_and_disconnect() {
    let mut d = ConnextIngestor::new();
    assert_eq!(at(&d, 0, "/route_controls"), json!(true));
    d.ingest(
        &encode_data_record(12, 2, 80, 4096, b"FPN/RP:F:FIX,N00000E000000"),
        1,
    );
    assert_eq!(at(&d, 1, "/route_controls"), json!(true));
    d.ingest(&handshake(0x1006), 2);
    assert_eq!(at(&d, 2, "/route_controls"), json!(false));
    d.reset();
    assert_eq!(at(&d, 3, "/route_controls"), json!(true));
}

#[test]
fn traffic_zero_slots_is_live_and_bad_framing_is_silent() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    for body in [vec![], vec![0; 31], vec![7], vec![1; 30]] {
        let batch = d.ingest(&record(0x3002, &body), 20);
        assert_eq!(at(&d, 20, "/features/3002/state"), json!("silent"));
        assert!(batch.events.is_empty());
    }
    let batch = d.ingest(&record(0x3002, &[0]), 100);
    assert!(
        matches!(batch.events.as_slice(),[flightdeck_link::connext::ConnextEvent::Traffic{ownship:None,targets}] if targets.is_empty())
    );
    assert_eq!(at(&d, 105, "/features/3002/state"), json!("live"));
    assert_eq!(at(&d, 105, "/features/3002/age_ms"), json!(5));
    assert_eq!(at(&d, 105, "/features/3002/rejected"), json!(4));
}

#[test]
fn extended_pressure_keeps_the_leading_float() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    for (ft, n) in [(832.25f32, 1), (-245., 8), (12786., 0)] {
        let mut body = ft.to_le_bytes().to_vec();
        body.extend(vec![77; n]);
        let batch = d.ingest(&record(0x2200, &body), 100);
        assert_eq!(
            batch.events,
            vec![flightdeck_link::connext::ConnextEvent::PressureAltitudeFeet(f64::from(ft))]
        );
    }
    assert_eq!(at(&d, 100, "/features/2200/state"), json!("live"));
    assert!(d.ingest(&record(0x2200, &[1; 3]), 200).events.is_empty());
}

fn equipment(n: usize) -> Vec<u8> {
    let mut body = Vec::new();
    for i in 0..n {
        body.extend([1, 2, 3, 4]);
        body.extend(format!("{:12}{:8}", format!("Radio {i}"), format!("{n}.2")).bytes());
    }
    record(0x1006, &body)
}

#[test]
fn one_complete_entry_is_a_list() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    d.ingest(&equipment(1), 1);
    assert_eq!(at(&d, 1, "/equipment"), json!("Radio 0 1.2"));
    assert_eq!(at(&d, 1, "/features/1006/state"), json!("live"));
}

#[test]
fn damaged_inventory_retries_once_per_revision_and_preserves_list() {
    let mut d = ConnextIngestor::new();
    let poll = encode_control_record(&[0, 0, 0, 0, 1, 6, 16, 0, 0]);
    let open = d.ingest(&handshake(0x1006), 0);
    assert_eq!(open.writes.iter().filter(|b| **b == poll).count(), 1);
    d.ingest(&record(0x1009, &[0; 34]), 1);
    d.ingest(&equipment(2), 2);
    let saved = d.inventory().to_vec();
    for revision in 0..3 {
        let t = 100 * revision + 10;
        let change = d.ingest(&record(0x1009, &[revision as u8; 34]), t);
        assert_eq!(change.writes.len(), usize::from(revision > 0));
        for i in 0..4 {
            let reply = d.ingest(&record(0x1006, &[0; 47]), t + i + 1);
            assert_eq!(
                reply.writes,
                if i == 0 { vec![poll.clone()] } else { vec![] }
            );
            assert_eq!(d.inventory(), saved);
            assert_eq!(
                at(&d, t + i + 1, "/issues/Invalid equipment list"),
                json!(revision * 4 + i + 1)
            );
        }
        d.ingest(&equipment(2), t + 7);
        assert!(d.ingest(&record(0x1006, &[]), t + 8).writes.is_empty());
    }
}

#[test]
fn updating_list_times_out_until_a_good_reply() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    d.ingest(&record(0x1009, &[7; 34]), 10);
    d.ingest(&equipment(3), 15);
    let saved = at(&d, 15, "/equipment");
    d.ingest(&record(0x1009, &[8; 34]), 100);
    assert_eq!(at(&d, 100, "/equipment_status"), json!("Updating"));
    d.ingest(&record(0x1006, &[0; 48]), 5200);
    d.ingest(&record(0x1009, &[8; 34]), 9500);
    assert_eq!(at(&d, 10099, "/equipment_status"), json!("Updating"));
    assert_eq!(at(&d, 10100, "/equipment_status"), json!("Last reported"));
    assert_eq!(at(&d, 10100, "/equipment"), saved);
    d.ingest(&equipment(1), 12000);
    assert_eq!(at(&d, 12000, "/equipment_status"), Value::Null);
    assert_eq!(d.inventory().len(), 1);
    d.reset();
    assert_eq!(at(&d, 12001, "/equipment"), Value::Null);
}

#[test]
fn compact_mirror_is_opaque_and_bounded() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    d.ingest(&record(0x1009, &[0; 34]), 1);
    for (n, changes) in [
        (1, true),
        (0, false),
        (1, false),
        (73, true),
        (1025, false),
        (1024, true),
        (1024, false),
    ] {
        let batch = d.ingest(&record(0x1009, &vec![42; n]), 10);
        assert_eq!(batch.writes.len(), usize::from(changes), "length {n}");
    }
    assert_eq!(d.inventory_revision(), 4);
    assert_eq!(at(&d, 10, "/features/1009/rejected"), json!(2));
}

#[test]
fn empty_sky_has_a_live_rate() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    for t in [10, 510, 1010] {
        d.ingest(&record(0x3002, &[0]), t);
    }
    assert_eq!(at(&d, 1050, "/features/3002/state"), json!("live"));
    assert_eq!(at(&d, 1050, "/features/3002/rate_hz"), json!(2.));
}

fn check_traffic(header: u8, tail: usize, count: usize) {
    use flightdeck_link::connext::ConnextEvent;
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    let mut body = vec![header];
    // First slot looks like ownship. Only the known header may identify it.
    body.extend([0; 31]);
    for i in 0..count {
        let mut target = vec![0, 0xef, 0xcd, 0xab, 0, 0, 0, 0, 0, 0, 80 + i as u8, 0x80];
        target.resize(31, 0);
        body.extend(target);
    }
    body.extend(vec![9; tail]);
    let batch = d.ingest(&record(0x3002, &body), 400);
    assert!(
        matches!(batch.events.as_slice(), [ConnextEvent::Traffic{ownship,targets}]
        if ownship.is_some()==(header==0) && targets.len()==count
        && targets.iter().all(|t|t.airborne))
    );
    assert_eq!(at(&d, 410, "/features/3002/state"), json!("live"));
    assert_eq!(at(&d, 410, "/features/3002/age_ms"), json!(10));
    assert_eq!(at(&d, 410, "/features/3002/rejected"), json!(0));
    for (reason, expected) in [
        ("Unknown traffic header", header != 0),
        ("Incomplete traffic slot", tail > 0),
    ] {
        assert_eq!(
            at(&d, 410, &format!("/issues/{reason}")),
            if expected { json!(1) } else { Value::Null }
        );
    }
}

#[test]
fn unknown_header_keeps_traffic_targets() {
    check_traffic(3, 0, 1);
    check_traffic(255, 0, 3);
    check_traffic(17, 0, 0);
}
#[test]
fn partial_slot_keeps_complete_traffic() {
    check_traffic(0, 1, 2);
    check_traffic(0, 30, 1);
    check_traffic(45, 15, 3);
}
#[test]
fn unknown_header_without_slots_is_counted_and_silent() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x1006), 0);
    for body in [vec![55], vec![7; 31]] {
        assert!(d.ingest(&record(0x3002, &body), 700).events.is_empty());
    }
    assert_eq!(at(&d, 700, "/features/3002/state"), json!("silent"));
    assert_eq!(at(&d, 700, "/issues/Unknown traffic header"), json!(2));
    assert_eq!(at(&d, 700, "/issues/Incomplete traffic slot"), json!(1));
}

#[test]
fn status_source_also_preserves_assembled_nmea_velocity() {
    let mut d = ConnextIngestor::new();
    d.ingest(&handshake(0x2010), 0);
    d.ingest(&record(0x2010, &[0, 0]), 20);
    assert_eq!(at(&d, 20, "/features/2010/state"), json!("live"));
    for (t, chunk) in [(30, b"$PGRMV,".as_slice()), (40, b"1.")] {
        d.ingest(&record(0x2010, chunk), t);
    }
    let packet = d.ingest(&record(0x2010, b"2,-2.3,0.5\r\n"), 50);
    assert!(matches!(
        packet.events.as_slice(),
        [flightdeck_link::connext::ConnextEvent::Velocity3d(_)]
    ));
    assert_eq!(at(&d, 50, "/features/2010/age_ms"), json!(30));
    assert_eq!(at(&d, 50, "/issues/Velocity only"), json!(1));
}
