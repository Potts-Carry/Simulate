//! Round-trip, file-seek, and SHA-256 tamper verification tests for `SMPK1` `.simpack` archives.

use sim_pack::{LoadedSyspack, PackError, PackageSource, SimpackArchive, builtin_x500_source};
use tempfile::TempDir;

#[test]
fn simpack_archive_round_trips_x500_and_supports_partial_file_reads() {
    let source = builtin_x500_source();
    let manifest = source.read_manifest_bytes().expect("x500 manifest");
    let usda = source
        .read_asset_bytes("assets/x500.usda")
        .expect("x500 usda");
    let design = source
        .read_asset_bytes("design/holybro_x500_v2.json")
        .expect("x500 design");
    let cams = source
        .read_asset_bytes("views/cameras.json")
        .expect("x500 cameras");

    let blob = SimpackArchive::build(
        "x500",
        "Holybro X500 V2 Quadrotor",
        "x500",
        "Holybro X500 V2",
        &[
            ("syspack.json", &manifest),
            ("assets/x500.usda", &usda),
            ("design/holybro_x500_v2.json", &design),
            ("views/cameras.json", &cams),
            ("ao/x500.ao", b"AOZ2dummy"),
        ],
    )
    .expect("build simpack");

    // Compressed archive must be substantially smaller than raw inputs.
    let raw_total = manifest.len() + usda.len() + design.len() + cams.len();
    assert!(
        blob.len() < raw_total / 3,
        "expected strong compression, got {} vs {raw_total}",
        blob.len()
    );

    let archive = SimpackArchive::from_bytes(blob.clone()).expect("parse simpack");
    assert_eq!(archive.header().id, "x500");
    assert!(archive.contains("ao/x500.ao"));
    assert_eq!(archive.read_entry("ao/x500.ao").expect("ao"), b"AOZ2dummy");
    let loaded = LoadedSyspack::load(&archive.into_package_source()).expect("load verified x500");
    assert_eq!(loaded.manifest().id, "x500");

    // Partial seek-based reads from disk return identical bytes.
    let tmp = TempDir::new().expect("tempdir");
    let file_path = tmp.path().join("x500.simpack");
    std::fs::write(&file_path, &blob).expect("write simpack");
    let header = SimpackArchive::read_header_from_file(&file_path).expect("read header");
    assert_eq!(header.id, "x500");
    let read_cams =
        SimpackArchive::read_entry_from_file(&file_path, "views/cameras.json").expect("read cams");
    assert_eq!(read_cams, cams);

    // Flipping a payload byte fails SHA-256 verification cleanly.
    let mut tampered = blob;
    let last = tampered.len() - 1;
    tampered[last] ^= 0xFF;
    let tampered_archive = SimpackArchive::from_bytes(tampered).expect("parse header still valid");
    let err = tampered_archive
        .read_entry("ao/x500.ao")
        .expect_err("tampered payload must fail");
    assert!(matches!(err, PackError::Archive { .. }), "unexpected {err}");
}
