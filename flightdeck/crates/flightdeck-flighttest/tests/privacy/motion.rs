//! A northbound track at 120 kt, 18 NM from departure to landing.
use super::{AIR, GROUND, LAT, Test, Track, decode_hex, encode_data_record, fs, redact};
use flightdeck_flighttest::{Verdict, report};
use flightdeck_link::connext::{
    device::flight, nmea::decode_ahrs, telemetry_encode::encode_pressure_altitude_record,
};
use std::path::Path;

#[derive(Clone, Copy, PartialEq)]
enum Feed {
    Panel,
    Device,
    Both,
}

fn flight_log(feed: Feed) -> Track {
    let mut r = Track::default();
    r.row("clock", "2026-01-01T12:00:00.000Z");
    r.phase(GROUND);
    for second in 0..=560 {
        r.ms = second * 1000;
        if second == 10 {
            r.phase(AIR);
        }
        if second == 550 {
            r.phase(GROUND);
        }
        let nm = second.saturating_sub(10).min(540) as f64 / 30.;
        let speed = if (10..550).contains(&second) {
            120.
        } else {
            0.
        };
        if !(246..=250).contains(&second) {
            if feed != Feed::Device {
                r.panel(nm, speed);
            }
            if feed != Feed::Panel {
                let point = if feed == Feed::Both && (310..=325).contains(&second) {
                    nm - 8.
                } else {
                    nm
                };
                r.device(point, speed, 3, 0);
            }
        }
        r.ms += 500;
        let ft = (nm.min(18. - nm) * 500.).min(3000.);
        motion(&mut r, ft, second % 7 == 0);
    }
    r
}

fn motion(r: &mut Track, ft: f64, split: bool) {
    for raw in [
        flight::attitude(0., 2., 1., [1, 2, 3]),
        encode_pressure_altitude_record(ft as f32),
    ] {
        if split && let [_, _, _, _, _, svc, _, _, body @ ..] = raw.as_slice() {
            let (a, b) = body.split_at(body.len() / 2);
            r.wire(&encode_data_record(4, 0, *svc, 0, a));
            r.wire(&encode_data_record(8, 0, *svc, 0, b));
        } else {
            r.wire(&raw);
        }
    }
    r.row("device_pressure", &format!("{:.3}", 1013.25 - ft / 30.));
}
fn export(r: &Track, out: &Path) -> Test {
    let file = out.parent().ok_or("directory")?.join("source.tsv");
    fs::write(&file, &r.text)?;
    redact(&file, out)?;
    Ok(())
}
fn lines(out: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let mut s = String::new();
    for n in 1.. {
        let file = out.join(format!("part-{n:03}.tsv"));
        if !file.exists() {
            break;
        }
        s.push_str(&fs::read_to_string(file)?);
    }
    Ok(s)
}
fn samples(text: &str) -> Result<Vec<(u64, String)>, Box<dyn std::error::Error>> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let mut fields = line.split('\t');
        let ms = fields.next().ok_or("time")?.parse()?;
        let stream = fields.next().ok_or("stream")?;
        let body = fields.next().ok_or("data")?;
        if stream == "device_pressure"
            || matches!(stream, "device_to_controller" | "controller_to_device")
                && matches!(decode_hex(body)?.get(5), Some(33 | 34))
        {
            rows.push((ms, line.to_owned()));
        }
    }
    Ok(rows)
}

fn check_flight(feed: Feed) -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    let r = flight_log(feed);
    export(&r, &out)?;
    let observed = samples(&lines(&out)?)?;
    // Last fix inside on departure at t=161, first inside on arrival at 399.
    // The transition itself is sampled as well, so the ground survey may
    // extend the protected disc a little farther.
    for (ms, _) in &observed {
        let t = ms / 1000;
        assert!((162..398).contains(&t), "ground or boundary motion at {ms}");
        assert!(!(247..251).contains(&t), "stale motion at {ms}");
        assert!(
            feed != Feed::Both || !(309..326).contains(&t),
            "disagreement at {ms}"
        );
    }
    let cruise = |row: &(u64, String)| (190000..240000).contains(&row.0);
    let expected = samples(&r.text)?
        .into_iter()
        .filter(cruise)
        .collect::<Vec<_>>();
    let kept = observed.into_iter().filter(cruise).collect::<Vec<_>>();
    assert!(!expected.is_empty());
    assert_eq!(
        kept, expected,
        "cruise including fragments must survive byte for byte"
    );
    Ok(())
}
#[test]
fn panel_ground_climb_cruise_and_arrival() -> Test {
    check_flight(Feed::Panel)
}
#[test]
fn device_ground_climb_cruise_and_arrival() -> Test {
    check_flight(Feed::Device)
}
#[test]
fn disagreement_ground_climb_cruise_and_arrival() -> Test {
    check_flight(Feed::Both)
}

#[test]
fn last_speed_and_heading_cannot_continue_to_landing() -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    export(&flight_log(Feed::Device), &out)?;
    let text = lines(&out)?;
    let last = text
        .lines()
        .rev()
        .find(|l| l.contains("\tdevice_gps\t"))
        .ok_or("last position")?;
    let mut fields = last.split('\t');
    let mut t = fields.next().ok_or("time")?.parse::<u64>()?;
    let mut fix = fields.nth(1).ok_or("gps")?.split(',');
    let mut nm = (fix.next().ok_or("lat")?.parse::<f64>()? - LAT) * 60.;
    let speed = fix.nth(3).ok_or("speed")?.parse::<f64>()?;
    let start = nm;
    assert!(
        (5.04..5.3).contains(&(18. - nm)),
        "track must reach the boundary"
    );
    let mut fragments = flightdeck_link::connext::framing::FragmentAssembler::new();
    for (ms, line) in samples(&text)? {
        if ms <= t || !line.contains("\tdevice_to_controller\t") {
            continue;
        }
        let data = decode_hex(line.split('\t').nth(2).ok_or("wire")?)?;
        if let [1, _, _, kind, 0, 33, 0, 0, raw @ ..] = data.as_slice()
            && let Some(body) = fragments.push(*kind, 0, 33, 0, raw)
        {
            let h = decode_ahrs(0, &body)
                .and_then(|a| a.magnetic_heading_deg)
                .ok_or("heading")?;
            nm += speed * h.to_radians().cos() * (ms - t) as f64 / 3600000.;
            t = ms;
        }
    }
    assert!(
        (nm - start).abs() < 1e-8 && 18. - nm > 5.04,
        "reconstructed {:.3} NM beyond last fix",
        nm - start
    );
    Ok(())
}

#[test]
fn private_record_counts_and_lengths_disappear() -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let mut baseline = None;
    for n in [1, 4] {
        let mut r = Track::default();
        r.phase(GROUND);
        r.device(0., 0., 1, 0);
        for i in 0..n {
            r.ms += 100;
            for (src, svc) in [
                (2, 80),
                (2, 48),
                (16, 48),
                (0, 16),
                (8, 16),
                (1, 0),
                (1, 34),
                (0, 33),
                (0, 34),
            ] {
                r.wire(&encode_data_record(12, src, svc, 0, &vec![7; 17 + i]));
            }
        }
        r.ms = 1000;
        r.device(0., 0., 1, 0);
        let out = d.path().join(n.to_string());
        export(&r, &out)?;
        let s = lines(&out)?;
        assert!(
            !s.contains("controller"),
            "private wire headers or lengths retained"
        );
        assert_eq!(baseline.get_or_insert(s.clone()), &s);
    }
    Ok(())
}
#[test]
fn missing_data_is_not_a_link_or_panel_fault() -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    let mut r = flight_log(Feed::Panel);
    r.wire(&encode_data_record(12, 1, 34, 0, b"private"));
    r.wire(&encode_data_record(4, 16, 48, 0, b"partial"));
    export(&r, &out)?;
    let result = report(&[&out], None)?;
    assert!(
        result
            .flights
            .first()
            .is_some_and(|f| !f.cut && !f.excluded && f.rows > 100)
    );
    for e in result.entries {
        assert!(
            !matches!(e.verdict, Verdict::Contradicted { .. }) && e.conflicts == 0,
            "{} {}",
            e.test.id,
            e.summary
        );
        if matches!(
            e.test.id.as_str(),
            "silent-channels" | "boxes" | "fisb-products" | "fpl-sequencing"
        ) {
            assert_eq!(e.have, 0);
        }
    }
    Ok(())
}

#[test]
fn before_after_gap_invalid_and_stale_samples_are_absent() -> Test {
    let mut r = Track::depart();
    r.ms = 50000;
    r.device(20., 120., 3, 0);
    r.ms = 50500;
    motion(&mut r, 3000., false);
    r.ms = 51000;
    r.row("gap", r#"{"from_ms":50600,"dropped":3,"reason":"backlog"}"#);
    r.phase(AIR);
    motion(&mut r, 3000., true);
    r.ms = 52000;
    r.device(30., 120., 3, 0);
    r.ms = 53000;
    r.device(40., 120., 3, 900);
    r.ms = 53700;
    motion(&mut r, 3000., false);
    r.ms = 54000;
    r.device(41., 120., 3, 0);
    r.ms = 54100;
    r.device(42., 120., 500, 0);
    r.ms = 54200;
    motion(&mut r, 3000., false);
    r.ms = 55000;
    r.device(43., 120., 3, 0);
    r.ms = 55100;
    motion(&mut r, 3000., false);
    r.land();
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    export(&r, &out)?;
    let text = lines(&out)?;
    assert!(samples(&text)?.is_empty(), "unbracketed sample leaked");
    assert!(
        report(&[&out], None)?
            .flights
            .first()
            .is_some_and(|f| !f.cut)
    );
    Ok(())
}

#[test]
fn first_outside_fix_cannot_authorize_earlier_rows_in_same_burst() -> Test {
    let mut r = Track::depart();
    r.ms += 10000;
    motion(&mut r, 1500., false);
    r.device(20., 100., 3, 0);
    r.ms += 500;
    r.device(21., 100., 3, 0);
    r.land();
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    export(&r, &out)?;
    assert!(
        samples(&lines(&out)?)?.is_empty(),
        "a later fix authorized an earlier sample"
    );
    Ok(())
}

#[test]
fn next_inside_fix_vetoes_even_with_faster_panel_updates() -> Test {
    let mut r = Track::depart();
    r.ms = 50000;
    r.device(8., 100., 3, 0);
    r.panel(12., 100.);
    r.ms += 100;
    motion(&mut r, 1500., false);
    r.ms += 100;
    r.panel(12.1, 100.);
    r.ms += 800;
    r.device(4.9, 100., 3, 0);
    r.land();
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    export(&r, &out)?;
    assert!(samples(&lines(&out)?)?.is_empty());
    Ok(())
}

#[test]
fn split_measurement_at_boundary_has_no_exported_prefix() -> Test {
    let mut r = Track::depart();
    let record = flight::attitude(1., 2., 3., [1, 2, 3]);
    let body = record.get(8..).ok_or("body")?;
    let (a, b) = body.split_at(8);
    r.ms = 50000;
    r.panel(10., 100.);
    r.ms += 200;
    r.wire(&encode_data_record(4, 0, 33, 0, a));
    r.ms += 200;
    r.panel(9., 100.);
    r.ms += 200;
    r.wire(&encode_data_record(8, 0, 33, 0, b));
    r.ms += 200;
    r.panel(4., 100.);
    r.land();
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    export(&r, &out)?;
    assert!(samples(&lines(&out)?)?.is_empty());
    Ok(())
}

#[test]
fn real_gap_after_a_hidden_tail_is_not_panel_silence() -> Test {
    let mut r = flight_log(Feed::Device);
    r.text = r
        .text
        .lines()
        .filter(|l| !l.starts_with("550000\tapp_state"))
        .map(|l| format!("{l}\n"))
        .collect();
    r.gap();
    r.device(18., 0., 3, 0);
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    export(&r, &out)?;
    let result = report(&[&out], None)?;
    let link = result
        .entries
        .iter()
        .find(|e| e.test.id == "link-health")
        .ok_or("link")?;
    assert_eq!(link.conflicts, 0, "{}", link.summary);
    Ok(())
}

#[test]
fn split_panel_fix_must_end_the_exported_track_after_cruise_motion() -> Test {
    let mut r = Track::depart();
    r.ms = 50000;
    r.panel(20., 120.);
    r.ms += 500;
    motion(&mut r, 3000., true);
    r.ms += 500;
    let gps =
        super::encode_nmea_rmc_record(super::latitude(20.03), super::LON, 120., 0., 0., 43251);
    let (a, b) = gps.get(8..).ok_or("body")?.split_at(20);
    r.wire(&encode_data_record(4, 2, 32, 0, a));
    r.wire(&encode_data_record(8, 2, 32, 0, b));
    r.land();
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    export(&r, &out)?;
    let text = lines(&out)?;
    assert!(!samples(&text)?.is_empty());
    assert!(
        text.lines()
            .any(|l| l.starts_with("51000\tdevice_to_controller\t")),
        "motion continued past the last exported GPS fix"
    );
    Ok(())
}

#[test]
fn short_private_excursion_breaks_the_gps_time_series() -> Test {
    let mut r = Track::depart();
    r.ms = 50000;
    r.panel(5.05, 120.);
    r.ms += 500;
    r.panel(5.02, 120.);
    r.ms += 500;
    r.panel(5.05, 120.);
    r.land();
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    export(&r, &out)?;
    let text = lines(&out)?;
    assert!(
        text.contains("50000\tdevice_to_controller")
            && text.contains("51000\tdevice_to_controller")
    );
    assert!(
        text.contains("51000\tgap\t"),
        "GPS epochs bridged a hidden interval"
    );
    Ok(())
}

#[test]
fn no_partial_attitude_across_a_long_panel_pause() -> Test {
    let mut r = Track::depart();
    r.ms = 50000;
    r.device(20., 120., 3, 0);
    r.panel(20., 120.);
    let record = flight::attitude(1., 2., 3., [1, 2, 3]);
    let (a, b) = record.get(8..).ok_or("body")?.split_at(8);
    r.wire(&encode_data_record(4, 0, 33, 0, a));
    r.ms += 1000;
    r.device(20.03, 120., 3, 0);
    r.ms += 800;
    r.wire(&encode_data_record(8, 0, 33, 0, b));
    r.ms += 200;
    r.device(20.06, 120., 3, 0);
    r.land();
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    export(&r, &out)?;
    let result = report(&[&out], None)?;
    let link = result
        .entries
        .iter()
        .find(|e| e.test.id == "link-health")
        .ok_or("link")?;
    assert!(
        samples(&lines(&out)?)?.is_empty(),
        "partial attitude across a replay gap"
    );
    assert_eq!(link.conflicts, 0, "{}", link.summary);
    Ok(())
}

#[test]
fn device_pressure_does_not_bridge_a_private_interval_without_panel() -> Test {
    let mut r = flight_log(Feed::Device);
    r.text = r
        .text
        .lines()
        .filter(|l| !l.contains("\tdevice_to_controller\t"))
        .map(|l| format!("{l}\n"))
        .collect();
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let out = d.path().join("safe");
    export(&r, &out)?;
    let text = lines(&out)?;
    assert!(
        text.contains("\tgap\t"),
        "no break after pressure was withheld"
    );
    Ok(())
}
