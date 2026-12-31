use super::{
    Flight, Report, Test, Verdict, fly, report,
    scenario::{
        uplinks::{advisory, packet, polygon, twgo},
        write,
    },
};
use flightdeck_flighttest::Entry;
use flightdeck_link::{
    connext::{encode_data_record, telemetry_encode::encode_pressure_altitude_record},
    fisb::dlac::encode_dlac_text,
};
use serde_json::{Value, json};
use std::{fmt::Write, fs};
type Trial = Result<Report, Box<dyn std::error::Error>>;
fn entry<'a>(r: &'a Report, id: &str) -> Result<&'a Entry, &'static str> {
    r.entries.iter().find(|v| v.test.id == id).ok_or("entry")
}
fn wire(log: &mut String, ms: u64, bytes: &[u8]) -> Test {
    write!(log, "{ms}\tdevice_to_controller\t")?;
    for b in bytes {
        write!(log, "{b:02x}")?;
    }
    log.push('\n');
    Ok(())
}
use super::scenario::uplinks::graphic;
fn weather(id: u16, body: &[u8], mut row: Value, count: u64) -> Trial {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let name = match id {
        8 => "tfr",
        413 => "metar",
        _ => "advisories",
    };
    let obj = row.as_object_mut().ok_or("object")?;
    obj.insert("from".into(), json!("2026-01-01T11:00:00Z"));
    obj.insert("until".into(), json!("2026-01-01T13:00:00Z"));
    obj.insert(
        "id".into(),
        json!(format!("fisb-{id}-{:02}-1", if id == 8 { 6 } else { 26 })),
    );
    fs::write(
        dir.path().join(format!("{name}.json")),
        json!([row]).to_string(),
    )?;
    let mut log = String::from(
        "0\tclock\t2026-01-01T12:00:00Z\n0\tapp_state\t{\"flight_phase\":\"airborne\"}\n",
    );
    let mut data = vec![1];
    data.extend(packet(id, 0, body, false));
    for n in 0..count {
        wire(
            &mut log,
            1000 * n,
            &encode_data_record(12, 16, 48, 0, &data),
        )?;
    }
    let file = dir.path().join("air.tsv");
    fs::write(&file, log)?;
    Ok(report(&[&file], Some(dir.path()))?)
}
#[test]
fn official_shape_compares_only_supplied_fields() -> Test {
    for row in [
        json!({"base_ft":1000}),
        json!({"text":"OFFICIAL NOTICE","cancelled":false,"top_ft":4000,
            "points":[[0.022,0.001],[0,0.022],[0,0],[0.022,0.001]]}),
        json!({"points":[{"lat":0,"lon":0},{"lat":0.022,"lon":0},{"lat":0,"lon":0.022}]}),
    ] {
        let r = weather(8, &graphic(), row, 1)?;
        let e = entry(&r, "fisb-tfr")?;
        assert_eq!(e.have, 1, "graphic needs structural evidence");
        assert!(
            !e.summary.contains("conflict") && !matches!(e.verdict, Verdict::Contradicted { .. }),
            "{e:?}"
        );
    }
    Ok(())
}
#[test]
fn shape_conflicts_surface_before_minimum() -> Test {
    for row in [
        json!({"cancelled":true}),
        json!({"base_ft":1100}),
        json!({"top_ft":3900}),
        json!({"points":[[0,0],[0.022,0],[0,0.025]]}),
        json!({"points":[[0,0],[0,0.022],[0,0.022]]}),
    ] {
        let r = weather(11, &advisory(1), row, 1)?;
        let e = entry(&r, "fisb-advisories")?;
        assert!(
            matches!(e.verdict, Verdict::NotEnoughData { have: 1, .. })
                && e.summary.contains("1 conflict so far:"),
            "{e:?}"
        );
    }
    Ok(())
}
#[test]
fn mismatched_archive_kinds_supply_no_evidence() -> Test {
    for (body, row) in [
        (graphic(), json!({"text":"NOT A SHAPE"})),
        (twgo("NOTAM-TFR TEST"), json!({"top_ft":4000})),
    ] {
        let r = weather(8, &body, row, 1)?;
        assert_eq!(entry(&r, "fisb-tfr")?.have, 0);
    }
    Ok(())
}
#[test]
fn repeated_twgo_is_one_report() -> Test {
    for (id, key) in [(8, "fisb-tfr"), (11, "fisb-advisories")] {
        let content = if id == 8 {
            "NOTAM-TFR TEST"
        } else {
            "AIRMET TEST"
        };
        let r = weather(id, &twgo(content), json!({"text":content}), 6)?;
        assert_eq!(entry(&r, key)?.have, 1);
    }
    Ok(())
}
#[test]
fn metar_spacing_is_not_a_conflict() -> Test {
    let data = encode_dlac_text("METAR KJFK 011200Z CLR  A2992\x1e");
    let r = weather(
        413,
        &data,
        json!({"station":"KJFK","issue":"011200Z","text":" CLR\r\nA2992 =  "}),
        10,
    )?;
    let e = entry(&r, "fisb-text")?;
    assert!(matches!(e.verdict, Verdict::Settled { .. }), "{e:?}");
    Ok(())
}
#[test]
fn twgo_spacing_but_not_case_is_ignored() -> Test {
    for (text, different) in [(" AIRMET\n  ICE = ", false), ("Airmet ICE=", true)] {
        let r = weather(
            11,
            &twgo("AIRMET ICE"),
            json!({"text":text,"cancelled":true}),
            1,
        )?;
        let e = entry(&r, "fisb-advisories")?;
        assert_eq!(e.have, 1);
        assert_eq!(
            e.summary.contains("conflict") || matches!(e.verdict, Verdict::Contradicted { .. }),
            different,
            "{}",
            e.summary
        );
    }
    Ok(())
}
#[test]
fn cockpit_minimums() -> Test {
    let r = report(&[], None)?;
    let mut wrong = Vec::new();
    for (id, n) in [
        ("ahrs-w3-bias", 100),
        ("ahrs-w3-scale", 50),
        ("ahrs-w4-axis", 100),
        ("gps-5hz", 1800),
        ("link-health", 1800),
        ("alt-baro-field", 3),
        ("alt-cabin-suction", 60),
        ("alt-check-false-alarms", 36000),
        ("fisb-text", 10),
        ("fisb-radar", 20),
        ("fisb-advisories", 3),
        ("fisb-tfr", 3),
        ("traffic-slots", 20),
    ] {
        let got = entry(&r, id)?.test.needs;
        if got != n {
            wrong.push((id, got));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    Ok(())
}
#[test]
fn single_bad_landing_stays_visible() -> Test {
    let r = fly(Flight::Fault)?;
    let e = entry(&r, "alt-baro-field")?;
    assert!(
        matches!(e.verdict, Verdict::NotEnoughData { have: 1, .. })
            && e.summary.contains("1 conflict so far:")
            && e.summary.contains("ft"),
        "{e:?}"
    );
    assert_eq!(serde_json::to_value(e)?.get("conflicts"), Some(&json!(1)));
    Ok(())
}
fn air() -> String {
    String::from("0\tapp_state\t{\"flight_phase\":\"airborne\"}\n")
}
fn gps(log: &mut String, ms: u64, offset: f64) -> Test {
    let lat = 40. + 350. / 600. + offset / 60.;
    writeln!(
        log,
        "{ms}\tdevice_gps\t{lat},{},0,2,100,180,5",
        -74. - 442. / 600.
    )?;
    Ok(())
}
fn legacy(log: String) -> Trial {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let file = d.path().join("log.tsv");
    fs::write(&file, log)?;
    Ok(report(&[&file], None)?)
}
#[test]
fn exposure_sums_continuous_intervals_only() -> Test {
    let mut log = air();
    for start in [0, 100000] {
        if start > 0 {
            log.push_str("100000\tgap\t{\"from_ms\":11000,\"reason\":\"backlog\",\"dropped\":12}\n100000\tapp_state\t{\"flight_phase\":\"airborne\"}\n");
        }
        for n in 0..=9 {
            let ms = start + n * 1200;
            writeln!(log, "{ms}\tdevice_pressure\t1013.25")?;
            wire(&mut log, ms, &encode_pressure_altitude_record(0.))?;
            gps(&mut log, ms, 0.)?;
        }
    }
    let r = legacy(log)?;
    let e = entry(&r, "alt-check-false-alarms")?;
    assert_eq!(e.have, 21, "two 10.8 second intervals");
    assert_eq!(e.evidence.len(), 2);
    Ok(())
}
fn passage(start: f64, end: f64, origin: &str) -> Trial {
    let mut log = air();
    wire(
        &mut log,
        0,
        &encode_data_record(
            12,
            16,
            80,
            4096,
            b"FPN/RP:ON:KJFK,N40384W073467:OF:N51,N40350W074442",
        ),
    )?;
    gps(&mut log, 1000, start)?;
    gps(&mut log, 2000, end)?;
    let next = format!("FPN/RP:ON:{origin},N40350W074442:OF:KJFK,N40384W073467");
    wire(
        &mut log,
        2100,
        &encode_data_record(12, 16, 80, 4096, next.as_bytes()),
    )?;
    legacy(log)
}
#[test]
fn flyby_requires_continuity_and_closing_distance() -> Test {
    for (a, b, origin, n) in [
        (1.5, 1.4, "N51", 1),
        (1.4, 1.3, "SBJ", 0),
        (1.3, 1.4, "N51", 0),
        (1.7, 1.6, "N51", 0),
        (0.1, 0.2, "N51", 0),
    ] {
        let r = passage(a, b, origin)?;
        assert_eq!(
            entry(&r, "fpl-sequencing")?.have,
            n,
            "{a} to {b} via {origin}"
        );
    }
    Ok(())
}
#[test]
fn damaged_saved_flights_are_isolated() -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let folder = |n: &str| d.path().join(n);
    let (a, b, missing, empty, old, broken) = (
        folder("a"),
        folder("b"),
        folder("absent"),
        folder("no-manifest"),
        folder("different-version"),
        folder("broken.tsv"),
    );
    write(&a, Flight::OneBank)?;
    write(&b, Flight::OtherBank)?;
    fs::create_dir(&empty)?;
    fs::create_dir(&old)?;
    fs::write(old.join("manifest.json"), r#"{"version":7,"parts":[]}"#)?;
    fs::write(
        &broken,
        "0\tapp_state\t{\"flight_phase\":\"airborne\"}\n1000\tapp_state\tbad\n",
    )?;
    let r = report(&[&a, &missing, &empty, &old, &broken, &b], None)?;
    assert_eq!(r.flights.len(), 6);
    for f in r.flights.iter().skip(1).take(4) {
        assert_eq!(serde_json::to_value(f)?.get("excluded"), Some(&json!(true)));
        assert!(!f.issues.is_empty() && f.used_through_ms.is_none());
    }
    assert!(r.markdown().contains("Flight 4 · excluded"));
    let e = entry(&r, "ahrs-w5-rate")?;
    assert!(matches!(e.verdict, Verdict::Settled { .. }));
    assert!(e.evidence.iter().all(|v| matches!(v.flight, 1 | 6)));
    assert!(
        r.entries
            .iter()
            .flat_map(|e| &e.evidence)
            .all(|v| matches!(v.flight, 1 | 6))
    );
    Ok(())
}
#[test]
fn one_aircraft_is_not_twenty_independent_targets() -> Test {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(d.path(), Flight::Normal)?;
    let file = d.path().join("part-002.tsv");
    let raw = fs::read_to_string(file)?;
    let traffic = raw
        .lines()
        .find(|line| line.split('\t').nth(2).and_then(|h| h.get(8..12)) == Some("0230"))
        .ok_or("traffic")?;
    let path = d.path().join("traffic.tsv");
    let mut log = String::from("0\tclock\t2026-01-01T12:00:00Z\n");
    for ms in 0..20 {
        writeln!(
            log,
            "{}\t{}",
            ms * 1000,
            traffic.split_once('\t').ok_or("row")?.1
        )?;
    }
    fs::write(&path, log)?;
    let r = report(&[&path], Some(d.path()))?;
    let e = entry(&r, "traffic-slots")?;
    assert!(
        matches!(&e.verdict,Verdict::NotEnoughData{have:20,need} if need.contains("aircraft")),
        "{:?}",
        e.verdict
    );
    Ok(())
}
#[test]
fn suction_uses_the_smaller_sample_count() -> Test {
    let mut log = String::from("0\tapp_state\t{\"flight_phase\":\"on_ground\"}\n");
    for n in 0..120 {
        let ms = n * 1000;
        if n == 59 {
            writeln!(log, "{ms}\tapp_state\t{{\"flight_phase\":\"airborne\"}}")?;
        }
        writeln!(log, "{ms}\tdevice_pressure\t1013.25")?;
        wire(&mut log, ms, &encode_pressure_altitude_record(0.))?;
        let speed = if n < 59 { 0 } else { 100 };
        writeln!(log, "{ms}\tdevice_gps\t0,0,0,2,{speed},180,5")?;
    }
    let r = legacy(log)?;
    let e = entry(&r, "alt-cabin-suction")?;
    assert!(
        matches!(e.verdict, Verdict::NotEnoughData { have: 59, .. }),
        "{:?}",
        e.verdict
    );
    Ok(())
}
#[test]
fn late_damage_rolls_back_flight_evidence() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(dir.path(), Flight::Normal)?;
    let file = dir.path().join("broken.tsv");
    let mut log = fs::read_to_string(dir.path().join("part-001.tsv"))?;
    log.push_str("300000\tapp_state\toops\n");
    fs::write(&file, log)?;
    let r = report(&[&file], None)?;
    assert!(
        r.entries
            .iter()
            .all(|v| v.evidence.is_empty() && v.have == 0)
    );
    assert!(r.references.is_empty());
    Ok(())
}

#[test]
fn conflict_summaries_name_the_mismatch() -> Test {
    let r = weather(8, &graphic(), json!({"top_ft":3000}), 1)?;
    let s = &entry(&r, "fisb-tfr")?.summary;
    assert!(
        s.contains("top") && s.contains("4000") && s.contains("3000"),
        "{s}"
    );
    let r = fly(Flight::Fault)?;
    let s = &entry(&r, "traffic-slots")?.summary;
    assert!(s.contains("alert"), "{s}");
    let r = fly(Flight::Frozen)?;
    let s = &entry(&r, "alt-check-false-alarms")?.summary;
    assert!(s.contains("static"), "{s}");
    Ok(())
}

#[test]
fn paired_counts_survive_different_flight_profiles() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let mut paths = Vec::new();
    for split in [20, 40] {
        let mut log = String::from("0\tapp_state\t{\"flight_phase\":\"on_ground\"}\n");
        for n in 0..60 {
            let ms = n * 1000;
            if n == split {
                writeln!(log, "{ms}\tapp_state\t{{\"flight_phase\":\"airborne\"}}")?;
            }
            writeln!(log, "{ms}\tdevice_pressure\t1013.25")?;
            wire(&mut log, ms, &encode_pressure_altitude_record(0.))?;
            let speed = if n < split { 0 } else { 100 };
            writeln!(log, "{ms}\tdevice_gps\t0,0,0,2,{speed},180,5")?;
        }
        let path = dir.path().join(format!("{split}.tsv"));
        fs::write(&path, log)?;
        paths.push(path);
    }
    let r = report(&paths.iter().map(|p| p.as_path()).collect::<Vec<_>>(), None)?;
    let e = entry(&r, "alt-cabin-suction")?;
    assert_eq!(e.have, 60);
    assert!(matches!(e.verdict, Verdict::Settled { .. }));
    Ok(())
}

#[test]
fn small_shape_keeps_distinct_nearby_vertices() -> Test {
    let body = polygon(1, 6, true);
    let r = weather(
        8,
        &body,
        json!({"points":[[0,0],[0,0.022],[0.00069,0],[0.022,0]]}),
        1,
    )?;
    let e = entry(&r, "fisb-tfr")?;
    assert_eq!(e.have, 1);
    assert!(!e.summary.contains("conflict"), "{}", e.summary);
    Ok(())
}

#[test]
fn both_closed_shapes_can_start_at_different_vertices() -> Test {
    let body = advisory(1);
    let r = weather(
        11,
        &body,
        json!({"points":[[0.022,0],[0,0.022],[0,0],[0.022,0]]}),
        1,
    )?;
    let e = entry(&r, "fisb-advisories")?;
    assert_eq!(e.have, 1);
    assert!(!e.summary.contains("conflict"), "{}", e.summary);
    Ok(())
}
