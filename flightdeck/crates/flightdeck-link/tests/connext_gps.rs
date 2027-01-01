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

#[derive(Clone, Copy, Debug, PartialEq)]
enum Clock {
    VoidFirst,
    Spike,
    Backward,
    Forward,
    WrongFirst,
    Midnight,
    Reconnect,
}

fn utc(clock: Clock, ms: u64, step: u64) -> String {
    let base = match clock {
        Clock::VoidFirst | Clock::WrongFirst if ms == 0 => 86_340_000,
        Clock::VoidFirst | Clock::WrongFirst => 50_400_000 - step,
        Clock::Spike if ms == 3000 => 54_000_000,
        Clock::Forward if ms >= 3000 => 54_000_000,
        Clock::Backward if ms >= 3000 => 50_382_000,
        Clock::Midnight => 86_397_000,
        Clock::Reconnect if ms >= 3000 => 43_200_000,
        _ => 50_400_000,
    };
    let t = (base + ms) % 86_400_000;
    format!(
        "{:02}{:02}{:02}.{:03}",
        t / 3600000,
        t / 60000 % 60,
        t / 1000 % 60,
        t % 1000
    )
}

fn check_clock(clock: Clock) {
    for (slow, fast) in [(true, false), (false, true), (true, true)] {
        let mut d = ConnextIngestor::new();
        let step = if fast { 200 } else { 1000 };
        let mut last = 0;
        for ms in (0..=10000).step_by(step) {
            if ms == 0 || (ms == 3000 && clock == Clock::Reconnect) {
                d.reset();
                d.ingest(&caps(), ms);
            }
            let void = ms == 0 && clock == Clock::VoidFirst;
            let time = utc(clock, ms, step as u64);
            let mut bytes = Vec::new();
            for lane in [0, 1] {
                if (lane == 0 && slow && ms % 1000 == 0) || (lane == 1 && fast) {
                    if void {
                        bytes.extend(nmea(
                            2 + lane,
                            "$GPRMC,235900,V,0000.0,N,00000.0,E,,,010126,0,W\r\n",
                        ));
                    } else {
                        bytes.extend(epoch(&time, lane));
                    }
                }
            }
            let mut events = d.ingest(&bytes, ms).events;
            events.extend(d.due_gps(ms + 150).events);
            let label = format!("{clock:?}, slow={slow}, fast={fast}, ms={ms}");
            assert!(fixes(&events) <= 1, "duplicate {label}");
            if void {
                assert!(
                    events
                        .iter()
                        .any(|e| matches!(e, ConnextEvent::Position(p) if !p.fix_valid)),
                    "{label}"
                );
                continue;
            }
            let valid = events
                .iter()
                .any(|e| matches!(e, ConnextEvent::Position(p) if p.fix_valid));
            let waiting = match clock {
                Clock::Spike => ms == 3000,
                Clock::Forward | Clock::Backward => (3000..3000 + 2 * step as u64).contains(&ms),
                Clock::WrongFirst => ms > 0 && ms < 3 * step as u64,
                _ => false,
            };
            assert!(ms - last <= 4000, "GPS gap {label}");
            if valid {
                last = ms;
            }
            let ready = (slow && ms % 1000 == 0) || d.fast_gps_active();
            assert_eq!(valid, !waiting && ready, "{label}");
        }
    }
}

#[test]
fn void_utc_cannot_block_first_fix() {
    check_clock(Clock::VoidFirst);
}

#[test]
fn isolated_hour_spike_is_ignored() {
    check_clock(Clock::Spike);
}

#[test]
fn backward_step_recovers_on_third_epoch() {
    check_clock(Clock::Backward);
}

#[test]
fn forward_step_waits_for_third_epoch() {
    check_clock(Clock::Forward);
}

#[test]
fn wrong_first_valid_clock_recovers() {
    check_clock(Clock::WrongFirst);
}

#[test]
fn midnight_and_reconnect_preserve_all_cadences() {
    check_clock(Clock::Midnight);
    check_clock(Clock::Reconnect);
}

#[test]
fn repeated_or_inconsistent_epochs_do_not_confirm_a_jump() {
    let mut d = ConnextIngestor::new();
    d.ingest(&caps(), 0);
    d.ingest(&epoch("120000", 0), 0);
    for (i, utc) in ["130000", "130000", "130001", "130020", "130021"]
        .into_iter()
        .enumerate()
    {
        for lane in [0, 1] {
            assert_eq!(
                fixes(&d.ingest(&epoch(utc, lane), 1000 + i as u64 * 1000).events),
                0,
                "{utc}"
            );
        }
    }
    assert_eq!(fixes(&d.ingest(&epoch("120006", 0), 6000).events), 1);
}

#[test]
fn pending_void_cannot_cancel_a_newer_fix() {
    let mut d = ConnextIngestor::new();
    let void = nmea(2, "$GPRMC,235900,V,0000.0,N,00000.0,E,,,010126,0,W\r\n");
    d.ingest(&void, 0);
    assert_eq!(fixes(&d.ingest(&epoch("140000", 0), 100).events), 1);
    assert_eq!(fixes(&d.due_gps(150).events), 0);
}

#[test]
fn replaying_recent_fast_epochs_cannot_roll_back_the_clock() {
    let mut d = ConnextIngestor::new();
    d.ingest(&caps(), 0);
    let epochs = [
        "120000.0", "120000.2", "120000.4", "120000.6", "120000.8", "120001.0",
    ];
    for (i, time) in epochs.into_iter().enumerate() {
        d.ingest(&epoch(time, 1), i as u64 * 200);
    }
    for (i, time) in epochs.into_iter().skip(2).enumerate() {
        assert_eq!(
            fixes(&d.ingest(&epoch(time, 1), 1200 + i as u64 * 200).events),
            0,
            "{time}"
        );
    }
}

// Tag each UTC with a distinct GGA height so duplicate positions are visible
// even when several complete epochs arrive in one read.
fn tagged_epoch(n: u64, fast: bool, base: u64) -> Vec<u8> {
    let ms = base + n * if fast { 200 } else { 1000 };
    let time = format!("1400{:02}.{:03}", ms / 1000, ms % 1000);
    let mut bytes = epoch(&time, u8::from(fast));
    let tag = (100 + n).to_string();
    if let Some(i) = bytes.windows(7).position(|w| w == b",100,M,")
        && let Some(height) = bytes.get_mut(i + 1..i + 4)
    {
        height.copy_from_slice(tag.as_bytes());
    }
    bytes
}

fn check_recovery(burst: u64, outage: bool, base: u64) {
    let mut d = ConnextIngestor::new();
    d.ingest(&caps(), 0);
    let fast = burst > 1;
    let start = if outage { 10000 } else { 0 };
    if outage {
        assert_eq!(fixes(&d.ingest(&epoch("140020", 0), 0).events), 1);
        assert_eq!(fixes(&d.ingest(&epoch("150030", 0), start).events), 0);
    } else {
        d.ingest(&epoch("235900", u8::from(fast)), 0);
    }
    let mut latest = None;
    let mut n = 0u64;
    for elapsed in (0..=8000).step_by(200) {
        let now = start + elapsed;
        let mut bytes = Vec::new();
        let next = if fast {
            (n + burst) * 200
        } else {
            // Alternating 400 ms late and 400 ms early.
            n * 1000 + if n.is_multiple_of(2) { 1400 } else { 600 }
        };
        if elapsed == next {
            for _ in 0..burst {
                bytes.extend(tagged_epoch(n, fast, base));
                n = n.wrapping_add(1);
            }
            bytes.extend(tagged_epoch(n - 1, fast, base));
        }
        let events = if bytes.is_empty() {
            d.due_gps(now).events
        } else {
            d.ingest(&bytes, now).events
        };
        for event in events {
            if let ConnextEvent::Position(p) = event {
                assert!(
                    p.fix_valid && p.altitude_m > latest,
                    "duplicate at {elapsed} ms"
                );
                latest = p.altitude_m;
            }
        }
        if elapsed == 4000 || elapsed == 8000 {
            assert_eq!(
                latest,
                Some((99 + n) as f64),
                "at {elapsed} ms, burst {burst}, base {base}"
            );
        }
    }
}

#[test]
fn wrong_first_clock_with_three_epoch_reads() {
    check_recovery(3, false, 0);
}

#[test]
fn wrong_first_clock_with_five_epoch_reads() {
    check_recovery(5, false, 0);
}

#[test]
fn wrong_first_clock_with_jittered_seconds() {
    check_recovery(1, false, 0);
}

#[test]
fn isolated_spike_after_ten_second_outage() {
    check_recovery(1, true, 30000);
    // Also cover a clock set back 18 seconds while the link was down.
    check_recovery(1, true, 12000);
}

#[test]
fn late_slow_twin_cannot_replace_the_newest_burst_fix() {
    let mut d = ConnextIngestor::new();
    d.ingest(&caps(), 0);
    d.ingest(&epoch("235900", 0), 0);
    for second in 1..=4 {
        let mut bytes = Vec::new();
        for i in 0..5 {
            bytes.extend(tagged_epoch((second - 1) * 5 + i, true, 0));
        }
        bytes.extend(tagged_epoch(second - 1, false, 0));
        let events = d.ingest(&bytes, second * 1000).events;
        if second == 4 {
            assert_eq!(fixes(&events), 1);
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, ConnextEvent::Position(p) if p.altitude_m == Some(119.)))
            );
        }
    }
    assert_eq!(fixes(&d.tick(4200).events), 0);
}
