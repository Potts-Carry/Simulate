use super::{
    Report, Test, Verdict,
    fisb::{circle, notice},
    report,
    scenario::uplinks::packet,
};
use flightdeck_link::connext::{device::flight, encode_data_record, telemetry_encode::*};
use std::{fmt::Write, fs};

fn replay(log: &str) -> Result<Report, Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let file = dir.path().join("session.tsv");
    fs::write(&file, log)?;
    let result = report(&[&file], None)?;
    assert!(!result.flights.first().ok_or("flight")?.cut);
    Ok(result)
}
fn entry<'a>(r: &'a Report, id: &str) -> Result<&'a flightdeck_flighttest::Entry, String> {
    r.entries
        .iter()
        .find(|e| e.test.id == id)
        .ok_or_else(|| format!("missing {id}"))
}
fn wire(log: &mut String, ms: u64, frame: &[u8]) -> Test {
    write!(log, "{ms}\tdevice_to_controller\t")?;
    for byte in frame {
        write!(log, "{byte:02x}")?;
    }
    log.push('\n');
    Ok(())
}
fn mark(log: &mut String, ms: u64, kind: &str, detail: &str) -> Test {
    writeln!(
        log,
        "# MARKER\t{ms}\t2026-01-01T12:00:00Z\t{kind}\t{detail}"
    )?;
    Ok(())
}
fn hold(
    key: &str,
    raw: &str,
    value: &str,
    var: f64,
    end: u64,
) -> Result<Report, Box<dyn std::error::Error>> {
    let mut log = String::new();
    mark(&mut log, 0, "STEP_START", key)?;
    wire(&mut log, 0, &encode_nmea_gga_record(0., 0., 0., 10, 43200))?;
    wire(
        &mut log,
        0,
        &encode_nmea_rmc_record(0., 0., 0., 0., var, 43200),
    )?;
    log.push_str("1\tdevice_gps\t0,0,0,2,0,0,5\n");
    let msg = format!("FPN/RP{raw}");
    wire(
        &mut log,
        100,
        &encode_data_record(12, 2, 80, 4096, msg.as_bytes()),
    )?;
    mark(&mut log, end, "STEP_END", &format!("{key} value={value}"))?;
    replay(&log)
}
const RIGHT: &str = ":H:FIX,123,AA0000,000,R,000,0244,10,0";
#[test]
fn right_minute_hold_alone_answers_course() -> Test {
    for (typed, answer) in [("244", "Magnetic"), ("256", "True")] {
        let r = hold("hold-course", RIGHT, typed, -12., 200)?;
        let e = entry(&r, "hold-course")?;
        assert!(
            matches!(e.verdict, Verdict::Settled { .. }) && e.summary.contains(answer),
            "{e:?}"
        );
        let facts = e.observations.join(" ");
        for field in ["0244", typed, "-12"] {
            assert!(facts.contains(field), "{facts}");
        }
        assert!(matches!(entry(&r, "hold-turn")?.verdict, Verdict::NotSeen));
    }
    Ok(())
}
#[test]
fn course_errors_and_freshness() -> Test {
    let r = hold("hold-left", RIGHT, "200", -12., 200)?;
    assert!(
        matches!(&entry(&r,"hold-course")?.verdict,Verdict::Contradicted{why} if why.contains("44.00") && why.contains("56.00"))
    );
    for (var, end) in [(-0.6, 200), (-12., 6000)] {
        let r = hold("hold-course", RIGHT, "244", var, end)?;
        assert!(matches!(
            entry(&r, "hold-course")?.verdict,
            Verdict::NotEnoughData { .. }
        ));
    }
    Ok(())
}
#[test]
fn turn_alone() -> Test {
    let r = hold(
        "hold-left",
        ":H:FIX,123,AA0000,000,L,000,0244,10,0",
        "244",
        0.,
        200,
    )?;
    assert!(matches!(
        entry(&r, "hold-turn")?.verdict,
        Verdict::Settled { .. }
    ));
    Ok(())
}
#[test]
fn distance_alone() -> Test {
    let r = hold(
        "hold-nm",
        ":H:FIX,000,AA0000,987,R,000,0244,20,1",
        "2",
        0.,
        200,
    )?;
    assert!(matches!(
        entry(&r, "hold-distance")?.verdict,
        Verdict::Settled { .. }
    ));
    Ok(())
}
#[test]
fn altitude_alone() -> Test {
    let r = hold(
        "hold-altitude",
        ":H:FIX,000,AA2000,000,R,123,0244,10,0",
        "2000",
        0.,
        200,
    )?;
    assert!(matches!(
        entry(&r, "hold-altitude")?.verdict,
        Verdict::Settled { .. }
    ));
    Ok(())
}
#[test]
fn all_distinct_unknown_holds_are_retained() -> Test {
    let mut log = String::new();
    for n in 0..40 {
        let raw = format!("FPN/RP:H:FIX,000,AA0000,000,X,000,0244,10,0,{n}");
        for _ in 0..2 {
            wire(
                &mut log,
                n,
                &encode_data_record(12, 2, 80, 4096, raw.as_bytes()),
            )?;
        }
    }
    let r = replay(&log)?;
    let e = entry(&r, "hold-unknown")?;
    assert_eq!(e.have, 40);
    assert_eq!(e.observations.len(), 40);
    assert!(
        e.observations
            .iter()
            .any(|s| s.contains("39 ms") && s.contains("0244,10,0,39"))
    );
    assert!(!e.summary.contains("0244"));
    Ok(())
}
#[test]
fn no_hold_is_an_answer_not_success() -> Test {
    let r = hold("hold-course", "", "244", -12., 200)?;
    let msg = "No hold in the panel reply";
    assert!(r.markdown().contains(msg), "missing no-hold message");
    let e = entry(&r, "hold-course")?;
    assert!(e.summary.contains(msg) && !matches!(e.verdict, Verdict::Settled { .. }));
    Ok(())
}
#[test]
fn every_entry_instructs_and_groups_the_pilot() -> Test {
    let r = report(&[], None)?;
    for e in &r.entries {
        let json = serde_json::to_value(e)?;
        assert!(
            json["test"]["how"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty()),
            "missing how for {}",
            e.test.id
        );
        assert_eq!(json["group"], e.test.location);
        assert!(json["progress"].is_string());
    }
    Ok(())
}
#[test]
fn markers_restore_value_and_active_step_from_replay() -> Test {
    let mut log = String::new();
    mark(&mut log, 0, "STEP_START", "hold-course")?;
    let r = replay(&log)?;
    assert_eq!(
        serde_json::to_value(entry(&r, "hold-course")?)?["step"]["active"],
        true
    );
    mark(&mut log, 100, "STEP_END", "hold-course value=244")?;
    let r = replay(&log)?;
    let e = serde_json::to_value(entry(&r, "hold-course")?)?;
    assert_eq!(e["step"]["active"], false);
    assert_eq!(e["step"]["value"], "244");
    assert_eq!(e["group"], "ramp");
    Ok(())
}
#[test]
fn unknown_channels_have_provenance_without_private_bytes() -> Test {
    let mut log = String::new();
    for (id, sub, body) in [
        (0x2299u16, 5, vec![1, 2]),
        (0x2299, 5, vec![1, 2]),
        (0x2299, 5, vec![3; 40]),
        (0x1008, 0, b"PRIVATE".to_vec()),
        (2, 0, b"PRIVATE".to_vec()),
        (0x1000, 0, b"PRIVATE".to_vec()),
        (0x1006, 0, [vec![0, 0, 25, 0], vec![65; 20]].concat()),
        (0x1007, 0, vec![65, 65, 65, 65, 9]),
        (0x1009, 0, vec![5]),
        (0x100a, 0, vec![6]),
        (0x100a, 0, b"PRIVATE".to_vec()),
    ] {
        let [src, svc] = id.to_le_bytes();
        wire(&mut log, 1, &encode_data_record(12, src, svc, sub, &body))?;
    }
    let r = replay(&log)?;
    let e = entry(&r, "unknown-data")?;
    let s = e.observations.join("\n");
    for needle in [
        "source 99",
        "service 22",
        "subtype 0005",
        "count 3",
        "[2, 40]",
        "distinct 2",
        "first 0102",
        "record 1",
        "1900",
        "09",
        "1009",
        "100a",
    ] {
        assert!(s.contains(needle), "{needle} in {s}");
    }
    for secret in ["PRIVATE", "50524956415445", "41414141", &"03".repeat(33)] {
        assert!(!s.contains(secret), "{s}");
    }
    Ok(())
}
#[test]
fn sweep_epochs_measure_but_do_not_vote() -> Test {
    let mut log = String::new();
    for ms in (0..=4000).step_by(200) {
        if ms == 1000 {
            mark(&mut log, ms, "PROBE_SWEEP_START", "groups=1")?;
        }
        if ms == 3000 {
            mark(&mut log, ms, "PROBE_STOPPED", "")?;
        }
        if ms == 1600 || ms == 2600 {
            continue;
        }
        let t = 43200 + (ms / 1000) as u32;
        for raw in [
            encode_nmea_gga_record(0., 0., 0., 10, t),
            encode_nmea_rmc_record(0., 0., 0., 0., -12., t),
        ] {
            if ms % 1000 == 0 {
                wire(&mut log, ms, &raw)?;
            }
            wire(
                &mut log,
                ms,
                &flight::fast_fix(&raw, ((ms % 1000) / 10) as u8).ok_or("epoch")?,
            )?;
        }
        wire(
            &mut log,
            ms,
            &encode_data_record(
                12,
                5,
                32,
                0,
                b"$GPGSA,A,3,01,02,03,04,05,06,07,08,09,10,,,1,1,1\r\n",
            ),
        )?;
    }
    let r = replay(&log)?;
    let e = entry(&r, "gps-5hz")?;
    let s = e.observations.join(" ");
    for needle in ["4.50 Hz", "10.0%", "400 ms", "probes", "0 missing"] {
        assert!(s.contains(needle), "{needle} missing in {s}");
    }
    assert!(e.have <= 2 && e.conflicts == 0, "{e:?}");
    let mut gap = String::new();
    for line in log.lines() {
        if line.contains("PROBE_STOPPED") {
            continue;
        }
        writeln!(&mut gap, "{line}")?;
        if line.contains("PROBE_SWEEP_START") {
            gap.push_str("1000\tgap\t{\"from_ms\":1000,\"reason\":\"backlog\",\"dropped\":1}\n1000\tapp_state\t{}\n");
        }
    }
    let g = replay(&gap)?;
    let e = entry(&g, "gps-5hz")?;
    assert_eq!(e.have, 0, "A recording gap cannot end a sweep");
    assert!(e.progress.contains("probes yes"));
    Ok(())
}
fn weather(log: &mut String, ms: u64, frame: Vec<u8>) -> Test {
    wire(
        log,
        ms,
        &encode_data_record(12, 16, 48, 0, &[vec![1], frame].concat()),
    )
}
#[test]
fn inventory_has_all_rows_even_without_a_receiver() -> Test {
    let r = report(&[], None)?;
    let e = entry(&r, "fisb-fields")?;
    assert!(matches!(e.verdict, Verdict::NotSeen));
    for label in [
        "blank location",
        "nonblank location",
        "label",
        "qualifier",
        "repeated header",
        "multi-record ring",
        "altitude pair",
        "radius",
        "alpha",
        "year offsets",
        "empty renewal",
        "amendment",
        "withdrawal",
        "reactivation",
        "outage",
        "frame 14",
        "frame 15",
        "time format 0",
        "time format 1",
        "time format 2",
        "time format 3",
    ] {
        assert!(
            e.observations.contains(&format!("{label}: not seen")),
            "missing {label}"
        );
    }
    Ok(())
}
#[test]
fn weather_fields_and_rejection_place() -> Test {
    let mut log = String::from("0\tclock\t2026-01-01T12:00:00Z\n");
    let mut bad = circle(1, 150, 1);
    *bad.last_mut().ok_or("alpha")? = 2;
    for (i, file) in [
        bad.clone(),
        bad,
        notice(1, "ABC", "NOTAM-D LOCAL"),
        notice(1, "   ", ""),
        circle(1, 150, 1),
    ]
    .iter()
    .enumerate()
    {
        weather(&mut log, i as u64 + 1, packet(8, 0, file, false))?;
    }
    for ms in [10, 310] {
        let mut frame = vec![0; 432];
        frame[6..13].copy_from_slice(&[32, 0, 0, 142, 0, 0, 143]);
        weather(&mut log, ms, frame)?;
    }
    let r = replay(&log)?;
    let e = entry(&r, "fisb-fields")?;
    let s = e.observations.join("\n");
    for needle in [
        "product 8",
        "Unsupported prism alpha",
        "count 2",
        "record 2",
        "first 1 ms",
        "nonblank location: 1",
        "empty renewal: 1",
        "300 ms",
        "frame 14: 2",
        "frame 15: 2",
        "alpha: 3",
        "radius: 3",
        "year offsets: 3",
    ] {
        assert!(s.contains(needle), "missing {needle} in {s}");
    }
    Ok(())
}

#[test]
fn amendments_are_not_repeats_or_stale_reactivations() -> Test {
    let mut log = String::from("0\tclock\t2026-01-01T12:00:00Z\n");
    let a = notice(1, "   ", "NOTAM-TFR ALPHA");
    let b = notice(1, "   ", "NOTAM-TFR BRAVO");
    let mut end = notice(1, "   ", "");
    end[10] &= !4;
    for (i, body) in [&a, &a, &b, &end, &a, &a].into_iter().enumerate() {
        weather(&mut log, i as u64, packet(8, 0, body, i == 5))?;
    }
    let mut invalid = packet(8, 0, &a, false);
    invalid[11] |= 1;
    invalid[12] |= 128;
    weather(&mut log, 10, invalid)?;
    let r = replay(&log)?;
    let s = entry(&r, "fisb-fields")?.observations.join("\n");
    for needle in [
        "amendment: 1",
        "withdrawal: 1",
        "reactivation: 1",
        "time format 3: 1",
        "Invalid header",
    ] {
        assert!(s.contains(needle), "missing {needle} in {s}");
    }
    Ok(())
}
#[test]
fn archived_questions_show_receipts_before_verification() -> Test {
    let mut log = String::from("0\tapp_state\t{\"flight_phase\":\"airborne\"}\n");
    let data = flightdeck_link::fisb::dlac::encode_dlac_text("METAR KJFK 011200Z CLR\x1e");
    for ms in 1..=4 {
        weather(&mut log, ms, packet(413, 0, &data, false))?;
    }
    let r = replay(&log)?;
    let e = entry(&r, "fisb-text")?;
    assert_eq!(e.have, 0);
    assert!(
        serde_json::to_value(e)?["progress"]
            .as_str()
            .is_some_and(|s| s.contains("4 of 10")),
        "no receipt count"
    );
    Ok(())
}

#[test]
fn graphics_and_repeated_header_coverage() -> Test {
    use super::scenario::uplinks::{advisory, graphic};
    let mut log = String::from("0\tclock\t2026-01-01T12:00:00Z\n");
    let polygon = graphic();
    let mut file = polygon[..6].to_vec();
    file[1] = 32;
    for points in [&polygon[25..37], &polygon[37..]] {
        let mut record = polygon[6..25].to_vec();
        let n = (record.len() + points.len()) as u8;
        record[0] = n >> 2;
        record[1] = n << 6;
        record[10] = (points.len() / 6 - 1) as u8;
        file.extend(record);
        file.extend(points);
    }
    let mut continuation = file[..6].to_vec();
    continuation.extend(&file[37..]);
    weather(&mut log, 10, packet(8, 1, &file[..37], false))?;
    weather(&mut log, 20, packet(8, 2, &continuation, false))?;
    let mut label = advisory(2);
    label[10] |= 1;
    label[13] |= 64;
    label.splice(15..15, [0; 3]);
    label.splice(11..11, [0; 7]);
    let n = (label.len() - 6) as u8;
    label[6] = n >> 2;
    label[7] = n << 6;
    weather(&mut log, 30, packet(14, 0, &label, false))?;
    let mut outage = notice(1, "   ", "FIS-B UNAVAILABLE");
    outage[8] = 156;
    outage[9] = 64;
    weather(&mut log, 40, packet(8, 0, &outage, false))?;
    let r = replay(&log)?;
    let s = entry(&r, "fisb-fields")?.observations.join("\n");
    for key in [
        "multi-record ring",
        "altitude pair",
        "repeated header",
        "label",
        "qualifier",
        "outage",
    ] {
        assert!(s.contains(&format!("{key}: 1")), "missing {key} in {s}");
    }
    Ok(())
}
