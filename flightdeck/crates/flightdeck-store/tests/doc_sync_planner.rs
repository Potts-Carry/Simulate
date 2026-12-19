//! Unit tests for `e2ee`, `sync_wire`, `DocSyncPlanner`, and two-device E2EE wire convergence.

use std::collections::BTreeMap;

use flightdeck_store::e2ee::{
    self, E2EE_VERSION, E2eeKeyMaterial, EnvelopeKind, inspect_envelope_key_id,
};
use flightdeck_store::{
    DOC_SYNC_COMPACT_OP_THRESHOLD, DocSyncActionMode, DocSyncKeyState, DocSyncPlanner,
    DocSyncWirePull, DocSyncWireServerOp, StoreError, decode_base64, encode_base64,
};

#[test]
fn base64_roundtrip_and_validation() {
    for sample in [
        b"".as_slice(),
        b"f",
        b"fo",
        b"foo",
        b"foobar",
        b"\x00\xff\x80\x7f\x01\xfe",
    ] {
        let enc = encode_base64(sample);
        assert_eq!(decode_base64(&enc), Ok(sample.to_vec()));
    }
    assert!(decode_base64("abc").is_err());
    assert!(decode_base64("%%%=").is_err());
    assert!(decode_base64("aa=a").is_err());
}

#[test]
fn e2ee_envelope_roundtrip_and_aad_rejection() {
    let key_a = E2eeKeyMaterial::from_smk([0x11_u8; 32]);
    let pt = b"N172SP fuel=56gal";
    let Ok(env) = e2ee::encrypt_with_nonce(
        &key_a,
        "pilot-a",
        "fleet",
        EnvelopeKind::Op,
        "op-uuid-1",
        pt,
        [0x42_u8; 24],
    ) else {
        panic_free_fail("encrypt failed");
        return;
    };
    assert_eq!(env.first().copied(), Some(E2EE_VERSION));
    assert_eq!(inspect_envelope_key_id(&env), Ok(key_a.key_id()));
    assert!(!env.windows(b"N172SP".len()).any(|w| w == b"N172SP"));
    assert_eq!(
        e2ee::decrypt(
            &key_a,
            "pilot-a",
            "fleet",
            EnvelopeKind::Op,
            "op-uuid-1",
            &env
        ),
        Ok(pt.to_vec())
    );
    assert_aad_mismatches_fail(&key_a, &env, pt);
}

fn assert_aad_mismatches_fail(key_a: &E2eeKeyMaterial, env: &[u8], pt: &[u8]) {
    let cases = [
        ("pilot-a", "profile", EnvelopeKind::Op, "op-uuid-1"),
        ("pilot-b", "fleet", EnvelopeKind::Op, "op-uuid-1"),
        ("pilot-a", "fleet", EnvelopeKind::Snapshot, "op-uuid-1"),
        ("pilot-a", "fleet", EnvelopeKind::Op, "op-uuid-2"),
    ];
    for (u, d, k, o) in cases {
        assert!(e2ee::decrypt(key_a, u, d, k, o, env).is_err());
    }
    assert!(e2ee::decrypt(key_a, "pilot-a", "fleet", EnvelopeKind::Op, "op-uuid-1", pt).is_err());
}

#[test]
fn e2ee_key_mismatch_reports_public_fingerprints() {
    let key_a = E2eeKeyMaterial::from_smk([0x11_u8; 32]);
    let key_b = E2eeKeyMaterial::from_smk([0x22_u8; 32]);
    let Ok(env) = e2ee::encrypt_with_nonce(
        &key_a,
        "pilot-a",
        "fleet",
        EnvelopeKind::Op,
        "op-1",
        b"payload",
        [0x09_u8; 24],
    ) else {
        panic_free_fail("encrypt failed");
        return;
    };
    let mismatch = e2ee::decrypt(&key_b, "pilot-a", "fleet", EnvelopeKind::Op, "op-1", &env);
    assert_eq!(
        mismatch,
        Err(StoreError::KeyMismatch {
            expected_key_id: key_b.key_id_hex(),
            remote_key_id: key_a.key_id_hex(),
        })
    );
}

#[test]
fn planner_anti_split_brain_probe() {
    let mut planner = DocSyncPlanner::new();
    let empty_pending = BTreeMap::new();
    let empty_etags = BTreeMap::new();
    let probes = planner.plan(100, true, true, &empty_pending, &empty_etags);
    assert_eq!(probes.len(), 3);
    assert!(
        probes
            .iter()
            .all(|a| a.mode == DocSyncActionMode::BootstrapProbe)
    );
    assert_eq!(planner.record_probe_result("profile", 0, None), "probing");
    assert_eq!(planner.record_probe_result("fleet", 0, None), "probing");
    assert_eq!(planner.record_probe_result("plans", 0, None), "create_smk");
    assert_eq!(planner.key_state(), &DocSyncKeyState::CanCreateNewKey);

    let mut second = DocSyncPlanner::new();
    assert_eq!(
        second.record_probe_result("fleet", 4, Some("0102030405060708".to_owned())),
        "import_smk"
    );
    assert!(
        second
            .plan(100, true, true, &empty_pending, &empty_etags)
            .is_empty()
    );
}

#[test]
fn planner_debounce_compaction_and_http_backoff() {
    let mut planner = DocSyncPlanner::new();
    planner.set_key_ready(true);
    planner.mark_dirty("fleet", 200);
    let pending = BTreeMap::from([("fleet".to_owned(), 1_usize)]);
    let etags = BTreeMap::new();
    assert!(
        !planner
            .plan(201, true, true, &pending, &etags)
            .iter()
            .any(|a| a.doc_id == "fleet")
    );
    assert!(
        planner
            .plan(202, true, true, &pending, &etags)
            .iter()
            .any(|a| a.doc_id == "fleet" && a.if_none_match.is_none())
    );
    planner.record_success("fleet", 202, false, DOC_SYNC_COMPACT_OP_THRESHOLD, false);
    planner.mark_dirty("fleet", 210);
    assert!(
        planner
            .plan(212, true, true, &pending, &etags)
            .iter()
            .any(|a| a.doc_id == "fleet" && a.include_compact_snapshot)
    );
    planner.record_http_error("fleet", 429, Some(45), 212);
    assert!(
        !planner
            .plan(250, true, true, &pending, &etags)
            .iter()
            .any(|a| a.doc_id == "fleet")
    );
    assert!(
        planner
            .plan(257, true, true, &pending, &etags)
            .iter()
            .any(|a| a.doc_id == "fleet")
    );
    planner.record_http_error("fleet", 401, None, 257);
    assert_eq!(planner.status_summary().auth_paused_docs, 1);
    assert_eq!(planner.status_summary().dirty_docs, 1);
    planner.notify_auth_changed(true);
    assert_eq!(planner.status_summary().auth_paused_docs, 0);
}

#[cfg(all(feature = "crdt-loro", not(target_arch = "wasm32")))]
#[test]
fn two_device_encrypted_wire_convergence_and_uuid_op_id() {
    use flightdeck_store::UserStore;
    use serde_json::json;

    let (Ok(id1), Ok(id2)) = (e2ee::random_uuid_v4(), e2ee::random_uuid_v4()) else {
        panic_free_fail("uuid failed");
        return;
    };
    assert_ne!(id1, id2);
    assert_eq!(id1.len(), 36);

    let key = E2eeKeyMaterial::from_smk([0x77_u8; 32]);
    let (Ok(ipad), Ok(mac)) = (UserStore::in_memory(), UserStore::in_memory()) else {
        panic_free_fail("in_memory failed");
        return;
    };
    assert!(
        ipad.mutate_loro_map_fields(
            "u1",
            "fleet",
            &["vehicles", "v1"],
            &[("tail_number", json!("N172SP"))],
            &id1,
        )
        .is_ok()
    );
    assert!(
        mac.mutate_loro_map_fields(
            "u1",
            "fleet",
            &["vehicles", "v1"],
            &[("fuel_burn_gph", json!(9.2))],
            &id2,
        )
        .is_ok()
    );
    assert_encrypted_convergence(&ipad, &mac, &key);
}

#[cfg(all(feature = "crdt-loro", not(target_arch = "wasm32")))]
fn assert_encrypted_convergence(
    ipad: &flightdeck_store::UserStore,
    mac: &flightdeck_store::UserStore,
    key: &E2eeKeyMaterial,
) {
    use serde_json::json;

    let (Ok(p1), Ok(p2)) = (
        ipad.build_encrypted_wire_push("u1", "fleet", key, true),
        mac.build_encrypted_wire_push("u1", "fleet", key, false),
    ) else {
        panic_free_fail("build_encrypted_wire_push failed");
        return;
    };
    let mut ops = Vec::new();
    for (seq, push) in [(1_u64, &p1), (2_u64, &p2)] {
        if let Some(op) = push.ops.first() {
            ops.push(DocSyncWireServerOp {
                server_seq: seq,
                op_id: op.op_id.clone(),
                payload_b64: op.payload_b64.clone(),
            });
        }
    }
    let pull = DocSyncWirePull {
        doc_id: "fleet".to_owned(),
        server_seq: 2,
        snapshot_b64: p1.compact_snapshot_b64.clone(),
        ops,
        etag: Some("W/\"sync-fleet-2\"".to_owned()),
    };
    assert_eq!(pull.probe_remote_key_id_hex(), Some(key.key_id_hex()));
    let (Ok(m1), Ok(m2)) = (
        ipad.apply_encrypted_wire_pull("u1", &pull, None, key),
        mac.apply_encrypted_wire_pull("u1", &pull, None, key),
    ) else {
        panic_free_fail("apply_encrypted_wire_pull failed");
        return;
    };
    assert_eq!(
        m1.pointer("/vehicles/v1/tail_number"),
        Some(&json!("N172SP"))
    );
    assert_eq!(m1.pointer("/vehicles/v1/fuel_burn_gph"), Some(&json!(9.2)));
    assert_eq!(m1, m2);
    assert_eq!(ipad.pending_op_count("u1", "fleet"), Ok(0));
    assert_eq!(mac.pending_op_count("u1", "fleet"), Ok(0));
}

fn panic_free_fail(msg: &str) {
    assert!(msg.is_empty(), "{msg}");
}
