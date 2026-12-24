use mbd_airdata::{ISA_P0_PA, impact_pressure_from_cas_pa};
use syspack::{
    InstrumentMechanism, MemoryPackageSource, PackageSource as _, SourceBinding, SyspackError,
    SyspackManifest,
};

use crate::{
    PackError, builtin_c172_package, builtin_p38g_package, builtin_p38g_source,
    builtin_wp3d_package, builtin_wp3d_source,
};

const MPH_TO_M_S: f64 = 0.447_04;
const KT_TO_M_S: f64 = 0.514_444;

#[test]
fn each_aircraft_gets_the_instruments_of_the_pack_it_pins() {
    let c172 = builtin_c172_package().unwrap();
    let p38 = builtin_p38g_package().unwrap();
    assert_ne!(c172.instrument_pack(), p38.instrument_pack());
    let pack = p38
        .instrument_pack()
        .expect("the P-38G pins the 1943 fighter pack");
    assert!(pack.instrument("manifold_pressure_1").is_some());
    assert!(p38.pitot_static_device("pitot_static").is_some());
}

/// FS-M-19-1492-A, flaps and gear up: 115 mph indicated is 113 mph on the
/// water column (instrument error +2) and 127 mph calibrated (installation error
/// -14). Flying 127 mph CAS through the P-38G's position-error table, its
/// pitot-static plumbing and the pack's airspeed indicator must read 115.
#[test]
fn the_p38g_airspeed_indicator_reproduces_the_aaf_installation_test() {
    let p38 = builtin_p38g_package().unwrap();
    let pec = p38.pitot_static_calibration().unwrap();
    let cas_m_s = 127.0 * MPH_TO_M_S;
    let water_column_m_s = pec.kcas_to_kias(0.0, cas_m_s / KT_TO_M_S) * KT_TO_M_S;
    let qc_true = impact_pressure_from_cas_pa(cas_m_s);
    // The total head reads true; the static holes sense the position error.
    let total_pa = ISA_P0_PA + qc_true;
    let static_pa = total_pa - impact_pressure_from_cas_pa(water_column_m_s);

    let spec = p38
        .instrument_pack()
        .unwrap()
        .instrument("airspeed")
        .unwrap();
    let InstrumentMechanism::Airspeed(mut asi) = spec.mechanism().unwrap() else {
        panic!("the airspeed instrument is not an airspeed indicator");
    };
    let mut reading = asi.step(1.0 / 60.0, total_pa, static_pa);
    for _ in 0..240 {
        reading = asi.step(1.0 / 60.0, total_pa, static_pa);
    }
    assert!(
        (reading.indicated - 115.0).abs() < 0.6,
        "indicated {} mph",
        reading.indicated
    );
}

#[test]
fn a_pin_on_another_revision_of_the_pack_refuses_the_vehicle() {
    let source = builtin_p38g_source();
    let mut text = String::from_utf8(source.read_manifest_bytes().unwrap()).unwrap();
    let pinned = text.find("\"manifest_sha256\": \"").unwrap() + 20;
    text.replace_range(pinned..pinned + 64, &"0".repeat(64));
    let manifest: SyspackManifest = serde_json::from_str(&text).unwrap();
    let assets = manifest
        .assets
        .keys()
        .map(|path| (path.clone(), source.read_asset_bytes(path).unwrap()))
        .collect();
    let tampered = MemoryPackageSource::new(text.into_bytes(), assets);
    assert!(matches!(
        crate::LoadedSyspack::load(&tampered),
        Err(PackError::Syspack(SyspackError::PinMismatch { .. }))
    ));
}

/// Resolve the aircraft pin so the evidence must travel with the exported pack.
/// Artwork keys include the printed scales that have no live signal binding.
#[test]
fn each_fighter_instrument_and_fixed_drawing_has_a_named_source() {
    use std::collections::BTreeSet;

    let vehicle = syspack::VerifiedSyspack::load(&builtin_p38g_source()).unwrap();
    let pack = super::resolve_pinned_pack(&vehicle).unwrap().unwrap();
    let document = pack.instrument_pack().unwrap();
    let art: serde_json::Value =
        serde_json::from_slice(pack.asset("artwork.json").unwrap()).unwrap();
    let fixed = art.get("fixed").unwrap().as_object().unwrap();
    let mut expected = BTreeSet::new();
    for item in &document.instruments {
        assert!(!item.name.trim().is_empty(), "{}", item.id);
        assert!(!item.source.trim().is_empty(), "{}", item.id);
        assert!(expected.insert(item.id.as_str()), "duplicate {}", item.id);
    }
    for key in fixed.keys() {
        assert!(expected.insert(key.as_str()), "ambiguous {key}");
    }

    let notes = std::str::from_utf8(pack.asset("PROVENANCE.md").unwrap()).unwrap();
    let mut indexed = BTreeSet::new();
    for row in notes
        .lines()
        .map(str::trim)
        .filter(|s| s.starts_with("| `"))
    {
        let cells: Vec<_> = row.trim_matches('|').split('|').map(str::trim).collect();
        let [id, name, evidence, limits] = cells.as_slice() else {
            panic!("missing provenance column in {row}");
        };
        let key = id.trim_matches('`');
        assert!(indexed.insert(key), "repeated evidence row for {key}");
        assert!(!name.is_empty() && !limits.is_empty(), "{row}");
        let (_, reference) = evidence.rsplit_once("][").expect(row);
        let label = reference.strip_suffix(']').expect(row);
        let target = format!("[{label}]: https://");
        assert!(notes.lines().any(|line| line.starts_with(&target)), "{row}");
    }
    assert_eq!(indexed, expected);
}

#[test]
fn wp3d_pins_its_dedicated_orion_instrument_pack_with_complete_provenance() {
    use std::collections::BTreeSet;

    let wp3d = builtin_wp3d_package().unwrap();
    let pack = wp3d
        .instrument_pack()
        .expect("WP-3D pins the wp3d-orion instrument pack");
    assert_eq!(pack.instruments.len(), 25);
    assert!(pack.instrument("torque_3").is_some());
    assert!(pack.instrument("tit_3").is_some());
    assert!(pack.instrument("rpm_3").is_some());
    assert!(pack.instrument("fuel_flow_3").is_some());
    assert!(wp3d.pitot_static_device("pitot_static").is_some());

    let vehicle = syspack::VerifiedSyspack::load(&builtin_wp3d_source()).unwrap();
    let resolved = super::resolve_pinned_pack(&vehicle).unwrap().unwrap();
    let art: serde_json::Value =
        serde_json::from_slice(resolved.asset("artwork.json").unwrap()).unwrap();
    let fixed = art.get("fixed").unwrap().as_object().unwrap();
    let mut expected = BTreeSet::new();
    for item in &pack.instruments {
        assert!(!item.name.trim().is_empty(), "{}", item.id);
        assert!(expected.insert(item.id.as_str()), "duplicate {}", item.id);
    }
    for key in fixed.keys() {
        assert!(expected.insert(key.as_str()), "ambiguous {key}");
    }
    for case in art.get("layered").unwrap().as_array().unwrap() {
        expected.insert(case.get("profile").unwrap().as_str().unwrap());
    }

    let notes = std::str::from_utf8(resolved.asset("PROVENANCE.md").unwrap()).unwrap();
    let mut indexed = BTreeSet::new();
    for row in notes
        .lines()
        .map(str::trim)
        .filter(|s| s.starts_with("| `"))
    {
        let cells: Vec<_> = row.trim_matches('|').split('|').map(str::trim).collect();
        let [id, name, evidence, limits] = cells.as_slice() else {
            panic!("missing provenance column in {row}");
        };
        let key = id.trim_matches('`');
        assert!(indexed.insert(key), "repeated evidence row for {key}");
        assert!(!name.is_empty() && !limits.is_empty(), "{row}");
        let (_, reference) = evidence.rsplit_once("][").expect(row);
        let label = reference.strip_suffix(']').expect(row);
        let target = format!("[{label}]: https://");
        assert!(notes.lines().any(|line| line.starts_with(&target)), "{row}");
    }
    assert_eq!(indexed, expected);
}

#[test]
fn wp3d_airspeed_indicator_reproduces_pitot_static_pec_calibration() {
    let wp3d = builtin_wp3d_package().unwrap();
    let pec = wp3d.pitot_static_calibration().unwrap();
    let spec = wp3d
        .instrument_pack()
        .unwrap()
        .instrument("airspeed")
        .unwrap();

    for (flap_norm, kcas, expected_kias) in [(0.0, 131.5, 130.0), (1.0, 122.5, 120.0)] {
        let cas_m_s = kcas * KT_TO_M_S;
        let indicated_m_s = pec.kcas_to_kias(flap_norm, kcas) * KT_TO_M_S;
        let qc_true = impact_pressure_from_cas_pa(cas_m_s);
        let total_pa = ISA_P0_PA + qc_true;
        let static_pa = total_pa - impact_pressure_from_cas_pa(indicated_m_s);

        let InstrumentMechanism::Airspeed(mut asi) = spec.mechanism().unwrap() else {
            panic!("WP-3D airspeed instrument is not an airspeed indicator");
        };
        let mut reading = asi.step(1.0 / 60.0, total_pa, static_pa);
        for _ in 0..240 {
            reading = asi.step(1.0 / 60.0, total_pa, static_pa);
        }
        assert!(
            (reading.indicated - expected_kias).abs() < 0.5,
            "flap {flap_norm}: expected {expected_kias} KIAS, got {} KIAS",
            reading.indicated
        );
    }
}

#[test]
fn wp3d_orion_dials_resolve_valid_source_bindings_against_wp3d_devices_and_engines() {
    let wp3d = builtin_wp3d_package().unwrap();
    let pack = wp3d.instrument_pack().expect("wp3d-orion pack");
    assert_eq!(pack.instruments.len(), 25);

    let (mut pitot_count, mut engine_count, mut system_count) = (0usize, 0usize, 0usize);
    for item in &pack.instruments {
        assert!(item.mechanism().is_ok(), "mechanism failed for {}", item.id);
        let binding = SourceBinding::parse(&item.source)
            .unwrap_or_else(|| panic!("invalid source binding {} for {}", item.source, item.id));
        match binding {
            SourceBinding::PitotStatic { device } => {
                assert!(
                    wp3d.pitot_static_device(&device).is_some(),
                    "WP-3D missing pitot_static device {device} for {}",
                    item.id
                );
                pitot_count += 1;
            }
            SourceBinding::Engine { index, quantity } => {
                assert!(
                    index < 4,
                    "engine index {index} out of range for {}",
                    item.id
                );
                assert!(
                    matches!(quantity.as_str(), "torque" | "itt" | "rpm" | "fuel_flow"),
                    "unexpected T56 quantity {quantity} for {}",
                    item.id
                );
                engine_count += 1;
            }
            SourceBinding::System { path } => {
                assert!(
                    matches!(
                        path.as_str(),
                        "attitude"
                            | "heading"
                            | "magnetic_heading"
                            | "clock"
                            | "fuel.tank_1"
                            | "fuel.tank_4"
                    ),
                    "unexpected system binding {path} for {}",
                    item.id
                );
                system_count += 1;
            }
        }
    }
    assert_eq!((pitot_count, engine_count, system_count), (3, 16, 6));
}
