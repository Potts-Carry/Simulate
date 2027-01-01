//! Which published edition is taken, what is refused, and that route text is read with it.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{
    CheckedFile, PublishedEdition, PublishedFile, PublishedNavdataError, RouteNavdata, hex,
};
use crate::rfc3339::parse_rfc3339_unix_s;
use crate::route_reading::tests::packs::{points_pack, procedures_pack};
use crate::route_reading::{PointIds, RouteReadRequest, RouteText};

/// Entries as the publisher writes them, with what is not read here.
fn index() -> Value {
    json!({
        "schema_version": 4,
        "disclaimer": "EXPERIMENTAL PROTOTYPE",
        "current": {"airac_code": "2613"},
        "editions": {
            "faa_dtpp": {"current": {"volumes": []}, "upcoming": null},
            "faa_nasr_waypoints": {
                "current": entry("2613", "2026-12-24", "2027-01-21", "nasr_waypoints.bin", &points_pack()),
                "upcoming": entry("2701", "2027-01-21", "2027-02-18", "nasr_waypoints.bin", b"next"),
            },
            "faa_cifp": {
                "current": entry("2613", "2026-12-24", "2027-01-21", "cifp_procedures.bin", &procedures_pack()),
                "upcoming": null,
            },
        },
    })
}

fn entry(cycle: &str, from: &str, until: &str, file: &str, bytes: &[u8]) -> Value {
    json!({
        "effective_date": from,
        "airac_code": cycle,
        "effective_from_utc": format!("{from}T09:01:00Z"),
        "effective_until_utc": format!("{until}T09:01:00Z"),
        "file": file,
        "size_bytes": bytes.len(),
        "sha256_hex": hex(&Sha256::digest(bytes)),
        "correction": {"number": 1, "reason": "a wrong beacon"},
        "site_path": format!("cycles/{from}/{file}"),
        "ipfs_url": null,
    })
}

fn at(utc: &str) -> f64 {
    parse_rfc3339_unix_s(utc).unwrap() as f64
}

fn in_force(index: &Value, utc: &str) -> Result<PublishedEdition, PublishedNavdataError> {
    PublishedEdition::in_force(index.to_string().as_bytes(), at(utc))
}

fn cycle_of(file: &PublishedFile) -> &str {
    &file.cycle.airac_code
}

fn edition() -> PublishedEdition {
    in_force(&index(), "2026-12-29T00:00:00Z").unwrap()
}

fn checked() -> (CheckedFile, CheckedFile) {
    let edition = edition();
    (
        edition.points.check(points_pack()).unwrap(),
        edition
            .procedures
            .unwrap()
            .check(procedures_pack())
            .unwrap(),
    )
}

#[test]
fn the_edition_changes_at_the_minute_its_cycle_does() {
    for (utc, cycle, has_procedures) in [
        ("2026-12-24T09:01:00Z", "2613", true),
        ("2027-01-21T09:00:59Z", "2613", true),
        ("2027-01-21T09:01:00Z", "2701", false),
    ] {
        let edition = in_force(&index(), utc).unwrap();
        assert_eq!(cycle_of(&edition.points), cycle, "{utc}");
        assert_eq!(edition.procedures.is_some(), has_procedures, "{utc}");
    }
    for utc in ["2026-12-24T09:00:59Z", "2027-02-18T09:01:00Z"] {
        let refused = in_force(&index(), utc);
        assert!(
            matches!(refused, Err(PublishedNavdataError::NotInForce)),
            "{utc}: {refused:?}"
        );
    }
}

#[test]
fn a_corrected_file_has_an_address_of_its_own() {
    let digest = hex(&Sha256::digest(points_pack()));
    assert_eq!(
        edition().points.path_and_query(),
        format!("cycles/2026-12-24/nasr_waypoints.bin?sha256={digest}")
    );
}

#[test]
fn an_index_that_is_not_understood_is_refused() {
    let page = PublishedEdition::in_force(b"<!DOCTYPE html>", 0.0);
    assert!(matches!(page, Err(PublishedNavdataError::Index(_))));
    let next_version = PublishedEdition::in_force(br#"{"schema_version": 5}"#, 0.0);
    assert!(matches!(
        next_version,
        Err(PublishedNavdataError::IndexVersion { found: 5 })
    ));
}

#[test]
fn a_listed_file_outside_the_site_is_not_taken() {
    for path in [
        "",
        "/cycles/nasr_waypoints.bin",
        "../nasr_waypoints.bin",
        "cycles/../../nasr_waypoints.bin",
        "https://example.com/nasr_waypoints.bin",
        "cycles/nasr_waypoints.bin?other",
    ] {
        let mut index = index();
        index["editions"]["faa_nasr_waypoints"]["current"]["site_path"] = json!(path);
        let refused = in_force(&index, "2026-12-29T00:00:00Z");
        assert!(refused.is_err(), "{path:?}: {refused:?}");
    }
}

#[test]
fn procedures_of_another_cycle_are_left_out() {
    let mut index = index();
    index["editions"]["faa_cifp"]["current"]["airac_code"] = json!("2612");
    let edition = in_force(&index, "2026-12-29T00:00:00Z").unwrap();
    assert_eq!(edition.procedures, None);
}

#[test]
fn a_file_with_another_size_or_content_is_refused() {
    let points = edition().points;
    let mut changed = points_pack();
    *changed.last_mut().unwrap() ^= 1;
    let mut cut_off = points_pack();
    cut_off.pop();
    for bytes in [changed, cut_off, b"<!DOCTYPE html>".to_vec(), Vec::new()] {
        assert!(matches!(
            points.check(bytes),
            Err(PublishedNavdataError::NotAsListed { .. })
        ));
    }
}

#[test]
fn a_listed_file_that_holds_something_else_is_refused() {
    let (points, procedures) = checked();
    let swapped = RouteNavdata::open(&procedures, None);
    assert!(matches!(
        swapped,
        Err(PublishedNavdataError::Contents { .. })
    ));

    let mut other_cycle = procedures_pack();
    other_cycle[12..16].copy_from_slice(b"2612");
    let procedures = CheckedFile {
        bytes: other_cycle,
        ..procedures
    };
    let refused = RouteNavdata::open(&points, Some(procedures)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "cycles/2026-12-24/cifp_procedures.bin does not hold the navigation data of cycle 2613"
    );
}

fn read(navdata: &RouteNavdata, utc: &str) -> (String, String) {
    let now_utc_s = at(utc);
    let words = "SBJ V3 MXE".split(' ').map(str::to_owned).collect();
    let reading = navdata.sources(now_utc_s).read(&RouteReadRequest {
        text: RouteText::Typed {
            words,
            route: Vec::new(),
            place: 0,
            departure: None,
        },
        point_ids: PointIds::numbered_from(1),
        user_points: Vec::new(),
        near: None,
        can_use_navdata: true,
        now_utc_s,
    });
    let idents: Vec<String> = reading.waypoints.into_iter().map(|p| p.ident).collect();
    (idents.join(" "), reading.unresolved.join(" "))
}

#[test]
fn a_route_is_read_with_the_data_only_while_it_is_in_force() {
    let (points, procedures) = checked();
    let both = RouteNavdata::open(&points, Some(procedures)).unwrap();
    assert_eq!(both.cycle().unwrap().airac_code, "2613");
    assert!(both.has_procedures());
    let read_now = read(&both, "2026-12-29T00:00:00Z");
    assert_eq!(read_now, ("SBJ PTW MXE".to_owned(), String::new()));

    let only_points = RouteNavdata::open(&points, None).unwrap();
    assert!(!only_points.has_procedures());
    let read_now = read(&only_points, "2026-12-29T00:00:00Z");
    assert_eq!(read_now, ("SBJ MXE".to_owned(), "V3".to_owned()));

    let expired = "2027-01-21T09:01:00Z";
    assert!(!both.is_in_force(at(expired)));
    let (_, unresolved) = read(&both, expired);
    assert!(unresolved.contains("V3"), "{unresolved}");
    assert!(!RouteNavdata::default().is_in_force(at("2026-12-29T00:00:00Z")));
}
