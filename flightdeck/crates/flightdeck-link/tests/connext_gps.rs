//! Rate selection, channel isolation and UTC epoch boundaries.
use flightdeck_link::connext::{
    ConnextEvent, ConnextIngestor, auth, encode_control_record, encode_data_record,
};

fn caps() -> Vec<u8> {
    let mut bytes = encode_control_record(auth::GREETING_BODY);
    bytes.extend(encode_control_record(auth::DEVICE_COUNTER_BODY));
    bytes.extend(auth::encode_capability_record());
    bytes.extend(encode_data_record(12, 0, 16, 0, &[]));
    bytes
}

fn nmea(source: u8, sentence: &str) -> Vec<u8> {
    encode_data_record(12, source, 32, 0, sentence.as_bytes())
}

fn epoch(time: &str, fast: u8) -> Vec<u8> {
    let mut bytes = nmea(
        2 + fast,
        &format!("$GPRMC,{time},A,0000.0,N,00000.0,E,60,10,010126,0,W\r\n"),
    );
    bytes.extend(nmea(
        fast,
        &format!("$GPGGA,{time},0000.0,N,00000.0,E,1,9,1,100,M,0,M,,\r\n"),
    ));
    bytes.extend(nmea(
        4 + fast,
        "$GPGSA,A,3,01,02,03,04,,,,,,,,,1.0,1.0,1.0\r\n",
    ));
    bytes
}

fn fixes(events: &[ConnextEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, ConnextEvent::Position(_)))
        .count()
}

#[test]
fn registration_is_additive_once_and_bounded() {
    let mut d = ConnextIngestor::new();
    let writes = d.ingest(&caps(), 0).writes;
    assert!(
        writes
            .windows(2)
            .any(|w| w == auth::encode_service_registration())
    );
    let mut expected = vec![0; 4];
    for src in [1, 3, 5] {
        expected.extend([0, src, 32, 0, 0, 1, 0, 1, src, 32, 0, 0]);
    }
    assert_eq!(writes.last(), Some(&encode_control_record(&expected)));
    assert!(
        d.ingest(&auth::encode_capability_record(), 10)
            .writes
            .is_empty()
    );
    d.reset();
    assert_eq!(d.ingest(&caps(), 0).writes, writes);
    for n in [0, 12, 33, 2048] {
        let mut body = vec![0; n];
        for (tuple, src) in body.as_chunks_mut::<4>().0.iter_mut().zip([1, 3, 5]) {
            tuple.copy_from_slice(&[src, 32, 0, 0]);
        }
        d.ingest(&encode_data_record(12, 0, 0, 0, &body), 1);
        assert!(!d.capabilities().fast_gps());
    }
}

#[test]
fn midnight_twins_fallback_and_reordered_data() {
    let mut d = ConnextIngestor::new();
    d.ingest(&caps(), 0);
    assert_eq!(fixes(&d.ingest(&epoch("235959.60", 0), 0).events), 1);
    assert_eq!(fixes(&d.ingest(&epoch("235959.60", 1), 1).events), 0);
    assert_eq!(fixes(&d.ingest(&epoch("235959.80", 1), 200).events), 0);
    assert_eq!(fixes(&d.ingest(&epoch("000000.00", 1), 400).events), 1);
    assert!(d.fast_gps_active());
    assert_eq!(fixes(&d.ingest(&epoch("235959.80", 0), 450).events), 0);
    assert_eq!(fixes(&d.ingest(&epoch("000000.00", 0), 460).events), 0);
    assert_eq!(fixes(&d.ingest(&epoch("000001.00", 0), 1400).events), 1);
    d.tick(1900);
    assert!(!d.fast_gps_active());
    assert_eq!(fixes(&d.ingest(&epoch("000002.00", 0), 2400).events), 1);
    let live = d.gps_status(2400);
    assert_eq!(
        live.pointer("/features/2001/state")
            .and_then(|v| v.as_str()),
        Some("live")
    );
    assert_eq!(
        d.gps_status(10400)
            .pointer("/features/2001/state")
            .and_then(|v| v.as_str()),
        Some("silent")
    );
}

#[test]
fn gps_only_checksum_and_split_timeout() {
    let mut d = ConnextIngestor::new();
    let sentence = "$GPGGA,120000,0000.0,N,00000.0,E,1,9,1,100,M,0,M,,";
    assert!(
        d.ingest(&nmea(0, &format!("{sentence}*FF")), 0)
            .events
            .is_empty()
    );
    let (a, b) = sentence.split_at(20);
    assert!(d.ingest(&nmea(0, a), 10).events.is_empty());
    let packet = nmea(0, b);
    for byte in packet {
        assert!(d.ingest(&[byte], 20).events.is_empty());
    }
    assert_eq!(fixes(&d.tick(169).events), 0);
    assert_eq!(fixes(&d.tick(170).events), 1);
    assert_eq!(fixes(&d.ingest(&epoch("120001", 0), 1020).events), 1);
    assert_eq!(fixes(&d.ingest(&epoch("120002", 1), 2020).events), 0);
    let status = d.gps_status(2020);
    assert_eq!(status.get("bad_checksum").and_then(|v| v.as_u64()), Some(1));
    assert_eq!(
        status.get("missing_checksum").and_then(|v| v.as_u64()),
        Some(4)
    );
    assert_eq!(
        status
            .pointer("/features/2001/state")
            .and_then(|v| v.as_str()),
        Some("not_offered")
    );
}

#[test]
fn split_immediately_before_invalid_checksum_is_not_a_missing_checksum() {
    let mut d = ConnextIngestor::new();
    d.ingest(
        &nmea(0, "$GPGGA,120000,0000.0,N,00000.0,E,1,9,1,100,M,0,M,,"),
        0,
    );
    d.ingest(&nmea(0, "*FF\r\n"), 2);
    assert_eq!(fixes(&d.tick(160).events), 0);
    assert_eq!(
        d.gps_status(160)
            .get("bad_checksum")
            .and_then(|v| v.as_u64()),
        Some(1)
    );
}

#[test]
fn complete_newer_epoch_does_not_get_stuck_behind_incomplete_one() {
    let mut d = ConnextIngestor::new();
    d.ingest(
        &nmea(0, "$GPGGA,120000,0000.0,N,00000.0,E,1,9,1,100,M,0,M,,"),
        0,
    );
    assert_eq!(fixes(&d.ingest(&epoch("120001", 0), 10).events), 1);
    assert_eq!(fixes(&d.tick(151).events), 0);
}

#[test]
fn invalid_advertisement_never_opens_a_session() {
    let mut d = ConnextIngestor::new();
    d.ingest(&encode_control_record(auth::GREETING_BODY), 0);
    d.ingest(&encode_control_record(auth::DEVICE_COUNTER_BODY), 0);
    d.ingest(&encode_data_record(12, 0, 0, 0, &[0; 32]), 0);
    assert!(!d.authenticated());
}

#[test]
fn bare_triple_completes_at_the_record_boundary() {
    let mut d = ConnextIngestor::new();
    let mut triple = nmea(0, "$GPGGA,120000,0000.0,N,00000.0,E,1,9,1,100,M,0,M,,");
    triple.extend(nmea(
        2,
        "$GPRMC,120000,A,0000.0,N,00000.0,E,60,10,010126,0,W",
    ));
    triple.extend(nmea(4, "$GPGSA,A,3,01,02,03,04,,,,,,,,,1.0,1.0,1.0"));
    assert_eq!(fixes(&d.ingest(&triple, 0).events), 1);
}

#[test]
fn slow_and_fast_halves_preserve_the_same_fix() {
    let mut d = ConnextIngestor::new();
    d.ingest(&caps(), 0);
    for (t, ms) in [("120000.00", 0), ("120000.20", 200), ("120000.40", 400)] {
        d.ingest(&epoch(t, 1), ms);
    }
    d.ingest(
        &nmea(0, "$GPGGA,120001,0000.0,N,00000.0,E,1,9,1,100,M,0,M,,\r\n"),
        1000,
    );
    d.ingest(
        &nmea(3, "$GPRMC,120001,A,0000.0,N,00000.0,E,60,10,010126,0,W\r\n"),
        1010,
    );
    let batch = d.tick(1150);
    assert!(
        batch
            .events
            .iter()
            .any(|ev| matches!(ev, ConnextEvent::GroundVector(_)))
    );
    assert!(
        batch
            .events
            .iter()
            .any(|ev| matches!(ev,ConnextEvent::Position(p) if p.altitude_m==Some(100.)))
    );
    assert!(d.tick(1160).events.is_empty());
}
