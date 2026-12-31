//! Ground reference is never a substitute for a recorded selection.
use flightdeck_flighttest::{Report, report};
use flightdeck_link::connext::telemetry_encode::encode_pressure_altitude_record;
use serde_json::{Value, json};
use std::{fmt::Write, fs};
type Test = Result<(), Box<dyn std::error::Error>>;

fn replay(
    selection: Value,
    drift: bool,
    gps_first: bool,
    (landing, tail): (u64, &str),
) -> Result<Report, Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    fs::write(
        dir.path().join("metar.json"),
        json!([{"from":"2026-01-01T11:00:00Z","until":"2026-01-01T13:00:00Z",
        "lat":0,"lon":0,"elevation_ft":0,"qnh_hpa":1020.}])
        .to_string(),
    )?;
    let mut log = String::from(
        "0\tclock\t2026-01-01T12:00:00Z\n0\tapp_state\t{\"flight_phase\":\"airborne\"}\n",
    );
    for n in 0..=80 {
        let ms = n * 1010;
        let pa = if drift { (n.min(60) * 4) as f32 } else { -183. };
        let gps = format!("{ms}\tdevice_gps\t0,0,0,5,90,0,0");
        if gps_first {
            writeln!(log, "{gps}")?;
        }
        write!(log, "{ms}\tdevice_to_controller\t")?;
        for b in encode_pressure_altitude_record(pa) {
            write!(log, "{b:02x}")?;
        }
        writeln!(log, "\n{ms}\tdevice_pressure\t1013.25")?;
        if !gps_first {
            writeln!(log, "{gps}")?;
        }
        if n % 10 == 0 {
            writeln!(log, "{ms}\tapp_state\t{selection}")?;
        }
    }
    log.push_str(tail);
    writeln!(
        log,
        "{landing}\tapp_state\t{{\"flight_phase\":\"on_ground\"}}"
    )?;
    let path = dir.path().join("air.tsv");
    fs::write(&path, log)?;
    Ok(report(&[&path], Some(dir.path()))?)
}

#[test]
fn only_a_matching_dial_at_landing_is_evidence() -> Test {
    for (qnh, standard, have) in [
        (None, false, 0),
        (Some(1000.), false, 0),
        (Some(1020.), true, 0),
        (Some(1020.), false, 1),
    ] {
        let r = replay(
            json!({"flight_phase":"airborne","baro_setting_hpa":qnh,"baro_standard":standard}),
            false,
            false,
            (81000, ""),
        )?;
        let e = r
            .entries
            .iter()
            .find(|e| e.test.id == "alt-baro-field")
            .ok_or("entry")?;
        assert_eq!(e.have, have, "{qnh:?} {standard}");
        if have > 0 {
            assert!(
                e.observations
                    .iter()
                    .any(|v| v.contains("landing error") && v.contains("ft"))
            );
        }
    }
    Ok(())
}

#[test]
fn repeated_app_rows_do_not_restart_the_drift_clock() -> Test {
    let r = replay(
        json!({"flight_phase":"airborne","baro_setting_hpa":1020.,"baro_standard":false}),
        true,
        false,
        (81000, ""),
    )?;
    let e = r
        .entries
        .iter()
        .find(|e| e.test.id == "alt-check-false-alarms")
        .ok_or("entry")?;
    assert!(
        e.summary.contains("OldSetting") || e.summary.contains("setting"),
        "{e:?}"
    );
    Ok(())
}

#[test]
fn a_note_is_not_a_dial() -> Test {
    let r = replay(
        json!({"flight_phase":"airborne"}),
        false,
        false,
        (
            81000,
            "# MARKER\t80900\t2026-01-01T12:01:20Z\tNOTE\tqnh=1020\n",
        ),
    )?;
    let e = r
        .entries
        .iter()
        .find(|e| e.test.id == "alt-baro-field")
        .ok_or("entry")?;
    assert_eq!(e.have, 0);
    Ok(())
}

#[test]
fn gps_first_in_each_burst_still_measures_drift() -> Test {
    let r = replay(
        json!({"flight_phase":"airborne","baro_setting_hpa":1020.,"baro_standard":false}),
        true,
        true,
        (81000, ""),
    )?;
    let e = r
        .entries
        .iter()
        .find(|e| e.test.id == "alt-check-false-alarms")
        .ok_or("entry")?;
    assert!(
        e.summary.contains("OldSetting") || e.summary.contains("setting"),
        "{e:?}"
    );
    Ok(())
}

#[test]
fn landing_cannot_use_pressure_older_than_the_fix_window() -> Test {
    let r = replay(
        json!({"flight_phase":"airborne","baro_setting_hpa":1020.,"baro_standard":false}),
        false,
        false,
        (84000, "82300\tdevice_gps\t0,0,0,5,90,0,0\n"),
    )?;
    let e = r
        .entries
        .iter()
        .find(|e| e.test.id == "alt-baro-field")
        .ok_or("entry")?;
    assert_eq!(e.have, 0);
    Ok(())
}
