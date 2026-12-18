#![cfg(all(feature = "crdt-loro", not(target_arch = "wasm32")))]
#![allow(missing_docs)]

use std::collections::BTreeMap;
use std::path::Path;

use flightdeck_store::{ServerSyncOp, SyncDocKind, SyncPullResponse, SyncPushRequest, UserStore};
use serde_json::json;
use tempfile::TempDir;

type R = Result<(), Box<dyn std::error::Error>>;

const USER_ID: &str = "pilot-01";

#[derive(Default)]
struct InMemoryDocSyncRelay {
    logs: BTreeMap<(String, String), Vec<ServerSyncOp>>,
}

impl InMemoryDocSyncRelay {
    fn sync(&mut self, user_id: &str, req: &SyncPushRequest) -> SyncPullResponse {
        let log = self
            .logs
            .entry((user_id.to_owned(), req.doc_id.clone()))
            .or_default();
        for op in &req.ops {
            if !log.iter().any(|existing| existing.op_id == op.op_id) {
                let next_seq = (log.len() as u64).wrapping_add(1);
                log.push(ServerSyncOp {
                    server_seq: next_seq,
                    op_id: op.op_id.clone(),
                    payload: op.payload.clone(),
                });
            }
        }
        let head = log.len() as u64;
        let ops: Vec<ServerSyncOp> = log
            .iter()
            .filter(|op| op.server_seq > req.since_seq)
            .cloned()
            .collect();
        SyncPullResponse {
            doc_id: req.doc_id.clone(),
            server_seq: head,
            snapshot: None,
            ops,
            etag: Some(format!("W/\"sync-{}-{head}\"", req.doc_id)),
        }
    }
}

fn seed_shared_baseline(ipad_db: &Path, mac_db: &Path, relay: &mut InMemoryDocSyncRelay) -> R {
    let fleet_doc = SyncDocKind::Fleet.doc_id();
    let ipad = UserStore::open(ipad_db)?;
    ipad.mutate_loro_map_fields(
        USER_ID,
        &fleet_doc,
        &["vehicles", "v-c172"],
        &[
            ("tail_number", json!("N172SP")),
            ("fuel_flow_gph", json!(8.5)),
        ],
        "seed-fleet-1",
    )?;
    let pull = relay.sync(USER_ID, &ipad.build_sync_push(USER_ID, &fleet_doc)?);
    drop(ipad.apply_sync_pull(USER_ID, &pull)?);

    let mac = UserStore::open(mac_db)?;
    let mac_pull = relay.sync(USER_ID, &mac.build_sync_push(USER_ID, &fleet_doc)?);
    let merged = mac.apply_sync_pull(USER_ID, &mac_pull)?;
    assert_eq!(
        merged
            .get("vehicles")
            .and_then(|v| v.get("v-c172"))
            .and_then(|v| v.get("tail_number"))
            .and_then(serde_json::Value::as_str),
        Some("N172SP")
    );
    Ok(())
}

fn apply_offline_edits(ipad_db: &Path, mac_db: &Path) -> R {
    let fleet_doc = SyncDocKind::Fleet.doc_id();
    let profile_doc = SyncDocKind::Profile.doc_id();
    let plans_doc = SyncDocKind::Plans.doc_id();

    let ipad = UserStore::open(ipad_db)?;
    ipad.mutate_loro_map_fields(
        USER_ID,
        &fleet_doc,
        &["vehicles", "v-c172"],
        &[("tail_number", json!("N999SK"))],
        "ipad-edit-tail",
    )?;
    ipad.mutate_loro_map_fields(
        USER_ID,
        &plans_doc,
        &["drafts", "flt-101"],
        &[("route_raw", json!("KCDW SBJ KEWR"))],
        "ipad-plan-draft",
    )?;
    ipad.set_atc_filing_status(
        USER_ID,
        "flt-101",
        br#"{"status":"ACTIVE","beacon":"4521"}"#.to_vec(),
    )?;

    let mac = UserStore::open(mac_db)?;
    mac.mutate_loro_map_fields(
        USER_ID,
        &fleet_doc,
        &["vehicles", "v-c172"],
        &[("fuel_flow_gph", json!(9.2))],
        "mac-edit-fuel",
    )?;
    mac.mutate_loro_map_fields(
        USER_ID,
        &profile_doc,
        &["contact"],
        &[("full_name", json!("Ada Lovelace"))],
        "mac-edit-profile",
    )?;
    Ok(())
}

fn sync_pair(
    ipad: &UserStore,
    mac: &UserStore,
    doc_id: &str,
    relay: &mut InMemoryDocSyncRelay,
) -> R {
    for store in [ipad, mac, ipad] {
        let push = store.build_sync_push(USER_ID, doc_id)?;
        let pull = relay.sync(USER_ID, &push);
        drop(store.apply_sync_pull(USER_ID, &pull)?);
    }
    Ok(())
}

#[test]
fn offline_concurrent_ipad_and_mac_edits_converge_while_atc_status_stays_isolated() -> R {
    let ipad_dir = TempDir::new()?;
    let mac_dir = TempDir::new()?;
    let ipad_db = ipad_dir.path().join("flightdeck-user.redb");
    let mac_db = mac_dir.path().join("flightdeck-user.redb");
    let mut relay = InMemoryDocSyncRelay::default();

    seed_shared_baseline(&ipad_db, &mac_db, &mut relay)?;
    apply_offline_edits(&ipad_db, &mac_db)?;

    let ipad = UserStore::open(&ipad_db)?;
    let mac = UserStore::open(&mac_db)?;
    let plans_doc = SyncDocKind::Plans.doc_id();
    let plans_push = ipad.build_sync_push(USER_ID, &plans_doc)?;
    for op in &plans_push.ops {
        let text = String::from_utf8_lossy(&op.payload);
        assert!(!text.contains("ACTIVE") && !text.contains("4521"));
    }
    let plans_pull = relay.sync(USER_ID, &plans_push);
    drop(ipad.apply_sync_pull(USER_ID, &plans_pull)?);

    for doc_id in [SyncDocKind::Fleet.doc_id(), SyncDocKind::Profile.doc_id()] {
        sync_pair(&ipad, &mac, &doc_id, &mut relay)?;
    }

    for store in [&ipad, &mac] {
        let fleet = store.read_loro_doc_json(USER_ID, &SyncDocKind::Fleet.doc_id())?;
        let vehicle = fleet
            .get("vehicles")
            .and_then(|v| v.get("v-c172"))
            .ok_or("missing v-c172")?;
        assert_eq!(
            vehicle
                .get("tail_number")
                .and_then(serde_json::Value::as_str),
            Some("N999SK")
        );
        assert_eq!(
            vehicle
                .get("fuel_flow_gph")
                .and_then(serde_json::Value::as_f64),
            Some(9.2)
        );
        let profile = store.read_loro_doc_json(USER_ID, &SyncDocKind::Profile.doc_id())?;
        assert_eq!(
            profile
                .get("contact")
                .and_then(|c| c.get("full_name"))
                .and_then(serde_json::Value::as_str),
            Some("Ada Lovelace")
        );
    }

    assert!(ipad.get_atc_filing_status(USER_ID, "flt-101")?.is_some());
    assert_eq!(mac.get_atc_filing_status(USER_ID, "flt-101")?, None);
    Ok(())
}
