//! The catalogue and live map must read the same out-of-order TWGO file.
use super::{Test, report, scenario::uplinks::packet};
use flightdeck_link::connext::encode_data_record;
use std::{fmt::Write, fs};

#[test]
fn segmented_withdrawal_matches_the_archive() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let header = [0x81, 16, 0, 0, 0, 0];
    let mut log = String::from(
        "0\tclock\t2026-01-01T12:00:00Z\n0\tapp_state\t{\"flight_phase\":\"airborne\"}\n",
    );
    for (time, segment, part) in [
        (300, 2, vec![0, 0, 0, 0, 13]),
        (800, 1, vec![2, 64, 99, 12]),
    ] {
        let mut data = vec![1];
        data.extend(packet(8, segment, &[header.to_vec(), part].concat(), false));
        write!(log, "{time}\tdevice_to_controller\t")?;
        for b in encode_data_record(12, 16, 48, 0, &data) {
            write!(log, "{b:02x}")?;
        }
        log.push('\n');
    }
    let path = dir.path().join("air.tsv");
    fs::write(&path, log)?;
    fs::write(
        dir.path().join("tfr.json"),
        r#"[{"from":"2026-01-01T11:00:00Z","until":"2026-01-01T13:00:00Z","id":"fisb-8-06-99","cancelled":true}]"#,
    )?;
    let result = report(&[&path], Some(dir.path()))?;
    let entry = result
        .entries
        .iter()
        .find(|e| e.test.id == "fisb-tfr")
        .ok_or("TFR")?;
    assert_eq!(entry.have, 1);
    assert!(!entry.summary.contains("conflict"));
    Ok(())
}

use super::Verdict;
use flightdeck_link::fisb::dlac::encode_dlac_text;
use serde_json::json;

pub(crate) fn circle(number: u8, radius: u128, years: u8) -> Vec<u8> {
    let mut file = vec![
        0x81,
        16,
        0,
        0,
        0,
        0,
        8,
        64,
        number,
        12,
        years << 5,
        0,
        0,
        0,
        15,
        0xd7,
        0,
        1,
        1,
        0,
        0,
        3,
        1,
        12,
        0,
    ];
    let bits = (2_u128 << 33) | (8 << 26) | (radius << 17) | (radius << 8);
    file.extend(bits.to_be_bytes().into_iter().skip(2));
    file
}
pub(crate) fn notice(number: u8, location: &str, content: &str) -> Vec<u8> {
    let mut file = vec![0x21, 16];
    file.extend(encode_dlac_text(location));
    let bytes = encode_dlac_text(content);
    file.extend([0, 0, (5 + bytes.len()) as u8, 0, number << 2, 52]);
    file.extend(bytes);
    file
}
fn catalogue(fault: &str) -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let mut log = String::from(
        "0\tclock\t2026-01-01T12:00:00Z\n0\tapp_state\t{\"flight_phase\":\"airborne\"}\n",
    );
    let mut rows = Vec::new();
    let mut ms = 0;
    for n in 1..=3 {
        rows.push(
            json!({"from":"2026-01-01T11:00:00Z","until":"2026-01-01T13:00:00Z",
        "id":format!("fisb-8-06-{n}"),"text":"NOTAM-TFR TEST","radius_nm":30.0,
        "start_utc_s":1767225600_i64,"end_utc_s":1767225600_i64+424*86400+43200}),
        );
        for body in [
            notice(n, "ABC", "NOTAM-D LOCAL"),
            notice(
                n,
                "   ",
                if fault == "identity" {
                    "NOTAM-TFR OTHER"
                } else {
                    "NOTAM-TFR TEST"
                },
            ),
            notice(
                n,
                "   ",
                if fault == "renewal" {
                    "NOTAM-TFR AMENDED"
                } else {
                    ""
                },
            ),
            circle(
                n,
                if fault == "radius" { 75 } else { 150 },
                if fault == "years" { 0 } else { 1 },
            ),
        ] {
            let mut data = vec![1];
            data.extend(packet(8, 0, &body, false));
            ms += 100;
            write!(log, "{ms}\tdevice_to_controller\t")?;
            for b in encode_data_record(12, 16, 48, 0, &data) {
                write!(log, "{b:02x}")?;
            }
            log.push('\n');
        }
    }
    let path = dir.path().join("air.tsv");
    fs::write(&path, log)?;
    fs::write(dir.path().join("tfr.json"), json!(rows).to_string())?;
    let r = report(&[&path], Some(dir.path()))?;
    let e = r
        .entries
        .iter()
        .find(|e| e.test.id == "fisb-tfr")
        .ok_or("TFR")?;
    if fault.is_empty() {
        assert!(matches!(e.verdict, Verdict::Settled { .. }), "{e:?}");
    } else {
        assert!(
            matches!(e.verdict, Verdict::Contradicted { .. })
                && e.summary.contains(match fault {
                    "radius" => "radius",
                    "years" => "end",
                    _ => "text",
                }),
            "{e:?}"
        );
    }
    Ok(())
}
#[test]
fn archive_separates_local_notam_and_empty_renewal() -> Test {
    catalogue("")
}
#[test]
fn archived_radius_contradiction() -> Test {
    catalogue("radius")
}
#[test]
fn archived_year_offset_contradiction() -> Test {
    catalogue("years")
}
#[test]
fn different_tfr_with_same_local_number() -> Test {
    catalogue("identity")
}
#[test]
fn amendment_instead_of_renewal() -> Test {
    catalogue("renewal")
}
#[test]
fn virtual_records_have_standard_framing() {
    use super::scenario::uplinks::{graphic, twgo};
    assert_eq!(twgo("AIRMET TURB").first().map(|v| v >> 4), Some(2));
    assert_eq!(graphic().first().map(|v| v >> 4), Some(8));
}
