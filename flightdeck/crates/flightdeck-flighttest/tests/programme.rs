//! Acceptance flights use only recorded bytes and independent ground references.
#[path = "scenario/fisb.rs"]
mod fisb;
#[path = "scenario/review.rs"]
mod review;
#[path = "scenario/round3.rs"]
mod round3;
#[path = "scenario/builder.rs"]
mod scenario;
use flightdeck_flighttest::{Report, Verdict, redact, report};
use scenario::{
    Flight,
    campaign::{exposure, series},
    write,
};
use std::io::Write;
use std::{fs, path::Path, time::Instant};
type Test = Result<(), Box<dyn std::error::Error>>;

fn fly(case: Flight) -> Result<Report, Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(dir.path(), case)?;
    Ok(report(&[dir.path()], Some(dir.path()))?)
}

#[test]
fn every_question_has_three_ground_trials() -> Test {
    walk(scenario::Variant::Clean)
}
#[test]
fn real_catalogue_walk() -> Test {
    walk(scenario::Variant::Real)
}
fn walk(mode: scenario::Variant) -> Test {
    let fly = |case| review::trial(case, mode);
    let nominal = series(Flight::Normal, mode)?;
    let fault = series(Flight::Fault, mode)?;
    let short = fly(Flight::Short)?;
    let baseline = exposure(Flight::Normal, mode)?;
    let frozen = exposure(Flight::Frozen, mode)?;
    let nav = series(Flight::Navigator, mode)?;
    let hybrid = fly(Flight::Hybrid)?;
    let press = fly(Flight::Pressurized)?;
    let outside = fly(Flight::Outside)?;
    assert!(nominal.entries.len() >= 30);
    let mut failed = Vec::new();
    for ((a, b), c) in nominal
        .entries
        .iter()
        .zip(&fault.entries)
        .zip(&short.entries)
    {
        let (good, bad, r1, r2) = match a.test.id.as_str() {
            "gps-only-navigator" => ("Navigator", "Hybrid", &nav, &hybrid),
            "pressurized-cabin" => ("Pressurized", "Outside", &press, &outside),
            "alt-check-false-alarms" => {
                ("Normal + sectors", "Frozen + sectors", &baseline, &frozen)
            }
            "gps-5hz" => ("Navigator", "Fault", &nav, &fault),
            _ => ("Normal", "Fault", &nominal, &fault),
        };
        let a = r1
            .entries
            .iter()
            .find(|x| x.test.id == a.test.id)
            .ok_or("nominal")?;
        let b = r2
            .entries
            .iter()
            .find(|x| x.test.id == b.test.id)
            .ok_or("fault")?;
        writeln!(
            std::io::stdout(),
            "| {mode:?} | {} | {good} | {bad} | {} | {} | {:?} | {:?} | {:?} |",
            a.test.id,
            a.have,
            b.have,
            a.verdict,
            b.verdict,
            c.verdict
        )?;
        if matches!(
            a.test.id.as_str(),
            "hold-unknown" | "fisb-fields" | "unknown-data"
        ) {
            if !matches!(a.verdict, Verdict::Seen)
                || a.have == 0
                || a.evidence.is_empty()
                || !matches!(c.verdict, Verdict::NotSeen)
            {
                failed.push(a.test.id.clone());
            }
            continue;
        }
        if !matches!(a.verdict, Verdict::Settled { .. })
            || !matches!(b.verdict, Verdict::Contradicted { .. })
            || !matches!(c.verdict, Verdict::NotEnoughData { .. } | Verdict::NotSeen)
            || a.have < a.test.needs
            || b.have < b.test.needs
            || a.evidence.is_empty()
            || b.evidence.is_empty()
        {
            failed.push(a.test.id.clone());
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
    Ok(())
}

fn verdict<'a>(r: &'a Report, id: &str) -> Result<&'a Verdict, &'static str> {
    r.entries
        .iter()
        .find(|v| v.test.id == id)
        .map(|v| &v.verdict)
        .ok_or("missing question")
}

#[test]
fn wrong_verdicts() -> Test {
    for case in [Flight::OneBank, Flight::Gap] {
        let r = fly(case)?;
        assert!(!matches!(
            verdict(&r, "ahrs-w5-rate")?,
            Verdict::Settled { .. }
        ));
        if case == Flight::Gap {
            assert!(r.flights.first().is_some_and(|f| !f.gaps.is_empty()));
        }
    }
    let cut = fly(Flight::Cut)?;
    assert!(cut.flights.first().is_some_and(|f| f.cut));
    assert!(matches!(
        verdict(&cut, "ahrs-w5-rate")?,
        Verdict::Settled { .. }
    ));
    let slip = fly(Flight::Slip)?;
    assert!(!matches!(
        verdict(&slip, "ahrs-w3-bias")?,
        Verdict::Settled { .. }
    ));
    let clock = fly(Flight::ClockStep)?;
    assert!(matches!(
        verdict(&clock, "ahrs-w5-rate")?,
        Verdict::Settled { .. }
    ));
    assert!(!matches!(
        verdict(&clock, "fisb-age")?,
        Verdict::Settled { .. }
    ));
    let wrong = fly(Flight::WrongScale)?;
    assert!(
        matches!(verdict(&wrong,"ahrs-w5-rate")?,Verdict::Contradicted{why} if why.contains("32.768"))
    );
    Ok(())
}

#[test]
fn several_flights_and_no_references() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let (a, b) = (dir.path().join("one"), dir.path().join("two"));
    write(&a, Flight::OneBank)?;
    write(&b, Flight::OtherBank)?;
    let r = report(&[&a, &b], None)?;
    assert_eq!(r.flights.len(), 2);
    assert!(matches!(
        verdict(&r, "ahrs-w5-rate")?,
        Verdict::Settled { .. }
    ));
    assert!(
        matches!(verdict(&r,"traffic-slots")?,Verdict::NotEnoughData{need,..} if need.contains("adsb"))
    );
    let fetch = r.references.join(" ");
    assert!(fetch.contains("KJFK") && !fetch.contains("N000XX") && !fetch.contains("ABCDEF"));
    Ok(())
}

#[test]
fn legacy_and_open_gap() -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let file = d.path().join("old.tsv");
    fs::write(
        &file,
        "0\tdevice_to_controller\t0108000c01220000\n25\tdevice_to_controller\t01",
    )?;
    let r = report(&[&file], None)?;
    assert!(r.flights.first().is_some_and(|f| f.cut && f.rows == 1));
    write(d.path(), Flight::OpenGap)?;
    let r = report(&[d.path()], None)?;
    assert!(r.flights.first().is_some_and(|f| f.cut));
    Ok(())
}

#[test]
fn private_bytes_and_endpoints_are_absent() -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(d.path(), Flight::Normal)?;
    let out = d.path().join("safe");
    redact(d.path(), &out)?;
    let r = report(&[&out], None)?;
    assert!(r.flights.first().is_some_and(|f| !f.cut && f.rows > 50));
    for part in fs::read_dir(&out)? {
        let bytes = fs::read(part?.path())?;
        for secret in [
            b"N000XX".as_slice(),
            b"ABCDEF",
            b"TEST0001",
            &[0xab, 0xcd, 0xef],
            &[0xef, 0xcd, 0xab],
            b"PRIVATE",
        ] {
            let hex = secret
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            for needle in [secret, hex.as_bytes()] {
                assert!(!bytes.windows(needle.len()).any(|w| w == needle));
            }
        }
    }
    scenario::check_positions(&out)?;
    Ok(())
}

#[test]
fn commands() -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(d.path(), Flight::Normal)?;
    for args in [
        vec!["list"],
        vec!["list", "--needs-reference"],
        vec!["report"],
        vec!["report", "--markdown"],
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_flightdeck-flighttest"))
            .args(&args)
            .arg(d.path())
            .output()?;
        assert!(output.status.success());
        let s = String::from_utf8(output.stdout)?;
        assert!(s.contains(if args.contains(&"--needs-reference") {
            "KJFK"
        } else {
            "ahrs-w5-rate"
        }));
    }
    Ok(())
}

#[test]
fn three_hours() -> Test {
    if cfg!(debug_assertions) {
        return Ok(());
    }
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(d.path(), Flight::Long)?;
    let start = Instant::now();
    let r = report(&[Path::new(d.path())], Some(d.path()))?;
    writeln!(std::io::stdout(), "three hours in {:?}", start.elapsed())?;
    assert!(start.elapsed().as_secs() < 60);
    assert!(r.flights.first().is_some_and(|f| f.rows > 150000 && !f.cut));
    Ok(())
}

#[test]
fn live_checkpoint_ignores_only_uncommitted_suffix() -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(d.path(), Flight::Short)?;
    let file = d.path().join("part-001.tsv");
    fs::OpenOptions::new()
        .append(true)
        .open(&file)?
        .write_all(b"4200\tdevice_pressure\t1013.250\n")?;
    assert!(
        report(&[d.path()], None)?
            .flights
            .first()
            .is_some_and(|f| f.cut)
    );
    let live = flightdeck_flighttest::checkpoint(d.path())?;
    assert!(live.flights.first().is_some_and(|f| !f.cut));
    Ok(())
}

#[test]
fn isolated_pressure_flights() -> Test {
    for (case, expected) in [
        (Flight::Normal, "0 candidate alerts, 0 vents"),
        (Flight::Frozen, "StaticBlocked"),
        (Flight::Pressurized, "0 candidate alerts, 0 vents"),
        (Flight::Leak, "CabinLeak"),
        (Flight::Window, "0 candidate alerts, 1 vents"),
        (Flight::Falling, "OldSetting"),
    ] {
        let r = exposure(case, scenario::Variant::Clean)?;
        let v = verdict(&r, "alt-check-false-alarms")?;
        let msg = match v {
            Verdict::Settled { value, .. } => value,
            Verdict::Contradicted { why } => why,
            _ => return Err("no pressure result".into()),
        };
        assert!(msg.contains(expected), "{case:?}: {msg}");
        for other in ["StaticBlocked", "CabinLeak", "OldSetting"] {
            if expected != other {
                assert!(!msg.contains(other), "{case:?}: {msg}");
            }
        }
    }
    Ok(())
}

#[test]
fn short_intervals_cannot_combine_across_loss() -> Test {
    let r = fly(Flight::Interrupted)?;
    let gps = verdict(&r, "gps-5hz")?;
    assert!(matches!(gps, Verdict::NotEnoughData { .. }), "{gps:?}");
    let e = r
        .entries
        .iter()
        .find(|e| e.test.id == "gps-5hz")
        .ok_or("gps")?;
    assert!(
        e.evidence
            .iter()
            .all(|x| x.to_ms <= 34900 || x.from_ms >= 35000)
    );
    Ok(())
}

#[test]
fn changed_complete_part_is_cut() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(dir.path(), Flight::Normal)?;
    let file = dir.path().join("part-001.tsv");
    fs::write(
        &file,
        fs::read_to_string(&file)?.replacen("device_pressure", "DEVICE_pressure", 1),
    )?;
    let r = report(&[dir.path()], None)?;
    assert!(
        r.flights
            .first()
            .is_some_and(|f| f.cut && f.issues.iter().any(|i| i.contains("hash")))
    );
    assert_eq!(r.settled, 0);
    Ok(())
}

#[test]
fn a_loaded_approach_is_not_activation() -> Test {
    let r = fly(Flight::Loaded)?;
    assert!(matches!(
        verdict(&r, "fpl-sequencing")?,
        Verdict::NotEnoughData { .. }
    ));
    Ok(())
}

#[test]
fn ground_setting_is_kept_for_the_climb() -> Test {
    let r = exposure(Flight::GroundSetting, scenario::Variant::Clean)?;
    assert!(
        matches!(verdict(&r,"alt-check-false-alarms")?,Verdict::Contradicted{why} if why.contains("OldSetting"))
    );
    Ok(())
}

#[test]
fn yaw_ranges_follow_the_two_turns() -> Test {
    let r = fly(Flight::Normal)?;
    let row = r
        .entries
        .iter()
        .find(|e| e.test.id == "ahrs-w5-rate")
        .ok_or("yaw")?;
    assert_eq!(row.evidence.len(), 2);
    assert!(
        row.evidence
            .iter()
            .all(|e| e.to_ms - e.from_ms < 15000 && e.from_ms >= 235000)
    );
    Ok(())
}

#[test]
fn below_threshold_on_both_sides_of_gap() -> Test {
    let r = fly(Flight::BetweenTurns)?;
    assert!(!matches!(
        verdict(&r, "ahrs-w5-rate")?,
        Verdict::Settled { .. }
    ));
    Ok(())
}

#[test]
fn recovery_clock_preserves_time_without_extending_a_range() -> Test {
    let r = fly(Flight::Recovered)?;
    assert!(matches!(verdict(&r, "fisb-age")?, Verdict::Settled { .. }));
    assert!(
        r.entries
            .iter()
            .flat_map(|e| &e.evidence)
            .all(|e| e.to_ms <= 379900 || e.from_ms >= 380000)
    );
    Ok(())
}

#[test]
fn unknown_products_cannot_confirm_the_inventory() -> Test {
    let r = fly(Flight::Unidentified)?;
    assert!(matches!(
        verdict(&r, "fisb-products")?,
        Verdict::NotEnoughData { .. }
    ));
    Ok(())
}

#[test]
fn ambiguous_archives_cannot_confirm_weather() -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(d.path(), Flight::Normal)?;
    let file = d.path().join("metar.json");
    let content: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(&file)?)?;
    let first = content.first().ok_or("missing reference")?;
    let mut second = first.clone();
    second
        .as_object_mut()
        .ok_or("object")?
        .insert("text".to_owned(), serde_json::json!("BKN010"));
    fs::write(file, serde_json::json!([first, second]).to_string())?;
    let r = report(&[d.path()], Some(d.path()))?;
    assert!(matches!(
        verdict(&r, "fisb-text")?,
        Verdict::NotEnoughData { .. }
    ));
    Ok(())
}

#[test]
fn pilot_summary_avoids_wire_dumps() -> Test {
    let r = fly(Flight::Normal)?;
    assert!(
        r.entries
            .iter()
            .all(|e| e.summary.chars().count() < 100 && !e.summary.contains("FPN/"))
    );
    Ok(())
}

#[test]
fn redacted_wire_stays_replayable() -> Test {
    use flightdeck_link::connext::{decode_hex, nmea::decode_nmea_position};
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(dir.path(), Flight::Normal)?;
    let out = dir.path().join("safe");
    redact(dir.path(), &out)?;
    let mut fixes = 0;
    for item in fs::read_dir(&out)? {
        let path = item?.path();
        if path.extension().is_none_or(|v| v != "tsv") {
            continue;
        }
        for row in fs::read_to_string(path)?.lines() {
            let Some((_, hex)) = row.split_once("\tdevice_to_controller\t") else {
                continue;
            };
            let frame = decode_hex(hex)?;
            let [1, a, b, _, src, svc, _, _, body @ ..] = frame.as_slice() else {
                return Err("bad header".into());
            };
            assert_eq!(usize::from(u16::from_le_bytes([*a, *b])), frame.len());
            assert_ne!((*src, *svc), (8, 16));
            if *svc == 32 {
                let point = decode_nmea_position(body).ok_or("bad GPS checksum")?;
                assert!((point.latitude_deg - (40. + 350. / 600.)).abs() < 0.055);
                fixes += 1;
            }
            if matches!(*svc, 0 | 16 | 48 | 80) {
                assert!(body.iter().all(|v| *v == 0));
            }
        }
    }
    assert!(fixes > 10);
    let json: serde_json::Value = serde_json::from_slice(&fs::read(out.join("manifest.json"))?)?;
    assert_eq!(
        json.get("start").and_then(|v| v.as_str()),
        Some("2026-01-01T12:00:00.000Z")
    );
    Ok(())
}

#[path = "scenario/replay.rs"]
mod replay;
#[path = "scenario/session.rs"]
mod session;
