use super::{Flight, Test, Verdict, report, write};
use serde_json::json;
use std::fs;

#[test]
fn unverified_receipts_never_claim_a_match() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(dir.path(), Flight::Normal)?;
    let r = report(&[dir.path()], None)?;
    for id in [
        "fisb-advisories",
        "fisb-tfr",
        "alt-baro-field",
        "traffic-slots",
        "fisb-text",
        "fisb-radar",
    ] {
        let e = r.entries.iter().find(|e| e.test.id == id).ok_or("entry")?;
        assert!(matches!(e.verdict, Verdict::NotEnoughData { have: 0, .. }));
        let v = serde_json::to_value(e)?;
        let progress = v["progress"].as_str().ok_or("progress")?;
        assert!(
            progress.contains("received") && !progress.starts_with("0 of"),
            "{id}: {progress}"
        );
    }
    Ok(())
}
#[test]
fn latest_empty_reply_stays_open_beside_saved_success() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let first = dir.path().join("test.tsv");
    fs::write(
        &first,
        "# MARKER\t0\t-\tSTEP_START\thold-altitude\n# MARKER\t1\t-\tSTEP_END\thold-altitude value=3000\n",
    )?;
    write(dir.path(), Flight::Normal)?;
    let r = report(&[&first, dir.path()], None)?;
    let e = r
        .entries
        .iter()
        .find(|e| e.test.id == "hold-altitude")
        .ok_or("altitude")?;
    let v = serde_json::to_value(e)?;
    assert_eq!(v["step"]["value"], "3000");
    assert_eq!(v["group"], "ramp");
    assert!(
        v["progress"]
            .as_str()
            .is_some_and(|s| s.contains("No hold in the panel reply"))
    );
    assert_eq!(v["step"]["needs_retry"], true);
    Ok(())
}
#[test]
fn numbered_part_and_first_fragment_locate_bad_uplinks() -> Test {
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let mut parts = Vec::new();
    for (i,log) in ["0\tclock\t2026-01-01T12:00:00Z\n",
        "# test\n1\tdevice_to_controller\t010900041030000001\n2\tdevice_to_controller\t010900081030000000\n"].iter().enumerate(){
        let name=format!("part-{:03}.tsv",i+1);
        fs::write(dir.path().join(&name),log)?;
        let digest=Sha256::digest(log.as_bytes()).iter().map(|b|format!("{b:02x}")).collect::<String>();
        parts.push(json!({"name":name,"rows":log.lines().count(),"sha256":digest}));
    }
    fs::write(
        dir.path().join("manifest.json"),
        json!({"version":2,"parts":parts}).to_string(),
    )?;
    let r = report(&[dir.path()], None)?;
    let e = r
        .entries
        .iter()
        .find(|e| e.test.id == "fisb-fields")
        .ok_or("inventory")?;
    assert!(e.observations.iter().any(|s|s.contains("part-002.tsv record 2") && s.contains("Incomplete weather uplink")));
    assert_eq!(
        e.have, 0,
        "a rejection alone is not a received field format"
    );
    assert!(matches!(e.verdict, Verdict::Seen));
    Ok(())
}
#[test]
fn ramp_receipt_is_visible_before_finish() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(dir.path(), Flight::Normal)?;
    let mut log = String::new();
    for file in ["part-001.tsv", "part-002.tsv"] {
        log.push_str(&fs::read_to_string(dir.path().join(file))?);
    }
    for (id, key) in [
        ("obs-variation", "obs-vor"),
        ("fpl-constraints-survive", "constraint"),
    ] {
        let mut prefix = String::new();
        for line in log.lines() {
            if line.contains(&format!("STEP_END\t{key} ")) {
                break;
            }
            prefix.push_str(line);
            prefix.push('\n');
        }
        let path = dir.path().join("test.tsv");
        fs::write(&path, prefix)?;
        let r = report(&[&path], None)?;
        let e = r.entries.iter().find(|e| e.test.id == id).ok_or("entry")?;
        let v = serde_json::to_value(e)?;
        assert_eq!(v["step"]["active"], true);
        assert!(
            v["progress"]
                .as_str()
                .is_some_and(|s| s.contains("received")),
            "{id} lacks receipt feedback"
        );
    }
    Ok(())
}

#[test]
fn successful_retry_shows_latest_reading() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let path = dir.path().join("test.tsv");
    let mut log = String::new();
    for (index, value) in [None, Some(2000), Some(3000)].into_iter().enumerate() {
        log.push_str(&format!(
            "# MARKER\t{index}\t-\tSTEP_START\thold-altitude\n"
        ));
        if let Some(ft) = value {
            let msg = format!("FPN/RP:H:FIX,000,AA{ft},000,R,000,0244,10,0");
            let wire =
                flightdeck_link::connext::encode_data_record(12, 2, 80, 4096, msg.as_bytes());
            let hex = wire.iter().map(|b| format!("{b:02x}")).collect::<String>();
            log.push_str(&format!("{index}\tdevice_to_controller\t{hex}\n"));
        }
        let ft = value.unwrap_or(2000);
        log.push_str(&format!(
            "# MARKER\t{index}\t-\tSTEP_END\thold-altitude value={ft}\n"
        ));
    }
    fs::write(&path, log)?;
    let r = report(&[&path], None)?;
    let e = r
        .entries
        .iter()
        .find(|e| e.test.id == "hold-altitude")
        .ok_or("entry")?;
    assert_eq!(e.group, "settled");
    assert!(
        e.summary.contains("3000") && !e.summary.contains("No hold"),
        "{}",
        e.summary
    );
    assert!(r.markdown().contains("No hold in the panel reply"));
    Ok(())
}

#[test]
fn unanswered_route_steps_cannot_borrow_an_old_verdict() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    write(dir.path(), Flight::Normal)?;
    let first = dir.path().join("test.tsv");
    for (key, id) in [
        ("restart", "fpl-gtn-restart"),
        ("send-wait", "fpl-send-latency"),
    ] {
        fs::write(
            &first,
            format!(
                "# MARKER\t0\t-\tSTEP_START\t{key}\n# MARKER\t1\t-\tSTEP_END\t{key} value=none\n"
            ),
        )?;
        let r = report(&[&first, dir.path()], None)?;
        let e = r.entries.iter().find(|e| e.test.id == id).ok_or("entry")?;
        assert_eq!(e.group, "ramp", "{key}");
        assert!(e.step.as_ref().is_some_and(|step| step.needs_retry));
        assert!(!e.progress.is_empty());
    }
    Ok(())
}
