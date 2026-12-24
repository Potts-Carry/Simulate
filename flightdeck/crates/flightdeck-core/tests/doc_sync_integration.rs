#![allow(missing_docs)]

use std::collections::BTreeMap;

use flightdeck_core::{FlightDeckSession, PlanetaryReference, UserStoreFplRepo};
use flightdeck_store::{DocSyncWirePull, DocSyncWirePush, DocSyncWireServerOp};
use icao_fpl::icao::{AerodromeLocation, CruisingLevel, FlightRules};
use icao_fpl::identity::{PilotContact, PilotProfile, UserId};
use icao_fpl::lifecycle::{ArtccCutoffGroup, FiledPlanMeta, FilingState, FilingStatus};
use icao_fpl::plan::{FlightPlanRecord, PlanId};
use icao_fpl::traits::{AircraftStore, FlightPlanStore, PilotProfileStore};
use icao_fpl::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, Field18Defaults, SurvivalAndAppearance, UserVehicle,
    VehicleId, VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};
use serde_json::Value;
use tempfile::TempDir;

type R = Result<(), Box<dyn std::error::Error>>;
const USER: &str = "pilot-e2ee-sub-01";
const T0: i64 = 1_780_000_000;

#[derive(Default)]
struct MockDocSyncServer {
    ops: BTreeMap<(String, String), Vec<DocSyncWireServerOp>>,
    snapshots: BTreeMap<(String, String), (u64, String)>,
}

impl MockDocSyncServer {
    fn handle(&mut self, user_id: &str, push: &DocSyncWirePush) -> DocSyncWirePull {
        let key = (user_id.to_owned(), push.doc_id.clone());
        let list = self.ops.entry(key.clone()).or_default();
        let mut head = list.last().map_or(0_u64, |o| o.server_seq);
        if let Some((snap_seq, _)) = self.snapshots.get(&key) {
            head = head.max(*snap_seq);
        }
        for op in &push.ops {
            if !list.iter().any(|existing| existing.op_id == op.op_id) {
                head = head.saturating_add(1);
                list.push(DocSyncWireServerOp {
                    server_seq: head,
                    op_id: op.op_id.clone(),
                    payload_b64: op.payload_b64.clone(),
                });
            }
        }
        if let Some(ref snap) = push.compact_snapshot_b64 {
            self.snapshots.insert(key.clone(), (head, snap.clone()));
        }
        let (snapshot_b64, after_seq) = if push.since_seq == 0 {
            self.snapshots
                .get(&key)
                .map_or((None, 0), |(s, b)| (Some(b.clone()), *s))
        } else {
            (None, push.since_seq)
        };
        let ops = list
            .iter()
            .filter(|o| o.server_seq > after_seq)
            .cloned()
            .collect();
        DocSyncWirePull {
            doc_id: push.doc_id.clone(),
            server_seq: head,
            snapshot_b64,
            ops,
            etag: Some(format!("W/\"sync-{}-{head}\"", push.doc_id)),
        }
    }
}

fn exchange_one(
    sess: &mut FlightDeckSession,
    server: &mut MockDocSyncServer,
    doc_id: &str,
    mode: &str,
    now_s: i64,
) -> Result<Value, Box<dyn std::error::Error>> {
    let req_s = sess.build_doc_sync_push_wire_json(USER, doc_id, mode, false)?;
    if mode == "sync" {
        assert!(!req_s.contains("N172GH"));
        assert!(!req_s.contains("Grace Hopper"));
        assert!(!req_s.contains("FS21-ACTIVE-77"));
    }
    let req: DocSyncWirePush = serde_json::from_str(&req_s)?;
    let resp = server.handle(USER, &req);
    let resp_s = serde_json::to_string(&resp)?;
    let out = sess.apply_doc_sync_http_response_json(
        USER,
        doc_id,
        mode,
        200,
        &resp_s,
        resp.etag.as_deref(),
        None,
        now_s,
    )?;
    Ok(serde_json::from_str(&out)?)
}

fn sample_vehicle(
    uid: &UserId,
    reg: &str,
    burn: f64,
) -> Result<UserVehicle, Box<dyn std::error::Error>> {
    let mut perf = VehiclePerformance {
        default_flight_rules: FlightRules::Ifr,
        default_level: CruisingLevel::AltitudeHundredsFt(80),
        ..VehiclePerformance::default()
    };
    perf.fuel_flow_lph = burn;
    Ok(UserVehicle {
        id: VehicleId::new("v-skyhawk")?,
        owner_user_id: uid.clone(),
        display_name: "Skyhawk".to_owned(),
        is_default: true,
        identity: VehicleIdentity {
            registration: reg.to_owned(),
            default_callsign: None,
            aircraft_type: AircraftTypeDesignator::Icao("C172".to_owned()),
            wake_turbulence: WakeTurbulenceCategory::Light,
            icao24_hex: None,
            home_base: Some("KCDW".to_owned()),
        },
        avionics: AvionicsEquipment::default(),
        field18_defaults: Field18Defaults::default(),
        sar: SurvivalAndAppearance::default(),
        performance: perf,
    })
}

fn sample_active_plan(
    uid: &UserId,
    v: &UserVehicle,
    p: &PilotProfile,
) -> Result<FlightPlanRecord, Box<dyn std::error::Error>> {
    let mut rec = FlightPlanRecord::new_draft(PlanId::new("flt-1")?, uid.clone(), v, p, T0);
    rec.plan.departure = Some(AerodromeLocation::parse("KCDW")?);
    rec.plan.destination = Some(AerodromeLocation::parse("KBOS")?);
    let snapshot = Box::new(rec.plan.clone());
    rec.filing = FilingState::Filed(FiledPlanMeta {
        provider_plan_id: "FS21-ACTIVE-77".to_owned(),
        status: FilingStatus::Active,
        filed_rules: FlightRules::Ifr,
        artcc_group: ArtccCutoffGroup::default(),
        atc_controlled: true,
        beacon_code: Some("1201".to_owned()),
        actual_departure_utc: Some(T0 + 300),
        close_arrival_location: None,
        sar_active: false,
        filed_at_unix: T0,
        sent_to_atc_at_unix: Some(T0),
        server_version: 3,
        version_stamp: Some("20261218000000003".to_owned()),
        last_synced_snapshot: snapshot,
        active_alerts: Vec::new(),
        last_coded_messages: Vec::new(),
    });
    rec.confirm_dc_frz_call(T0);
    Ok(rec)
}

fn seed_ipad_and_push(
    dir_ipad: &TempDir,
    ipad: &mut FlightDeckSession,
    server: &mut MockDocSyncServer,
    uid: &UserId,
    smk: [u8; 32],
) -> R {
    let probe_plan: Value = serde_json::from_str(&ipad.plan_doc_sync_json(USER, T0, true, true))?;
    assert_eq!(probe_plan.as_array().map(Vec::len), Some(3));
    let mut action = String::new();
    for doc_id in ["profile", "fleet", "plans"] {
        let out = exchange_one(ipad, server, doc_id, "bootstrap_probe", T0)?;
        action = out
            .get("action_required")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
    }
    assert_eq!(action, "create_smk");

    ipad.set_doc_sync_master_key(smk);
    let mut pilot = PilotProfile::new(uid.clone());
    pilot.contact = PilotContact {
        full_name: "Grace Hopper".to_owned(),
        phone: "555-0101".to_owned(),
        home_base: "KCDW".to_owned(),
        home_base_phone: None,
    };
    let vehicle = sample_vehicle(uid, "N172GH", 8.5)?;
    let plan = sample_active_plan(uid, &vehicle, &pilot)?;
    let repo = UserStoreFplRepo::open_in_dir(dir_ipad.path())?;
    repo.save_pilot_profile(&pilot)?;
    repo.upsert_vehicle(vehicle)?;
    repo.upsert_plan(plan)?;
    for doc_id in ["profile", "fleet", "plans"] {
        let _ = exchange_one(ipad, server, doc_id, "sync", T0 + 5)?;
    }
    Ok(())
}

#[test]
fn e2ee_bootstrap_anti_split_brain_convergence_and_atc_isolation() -> R {
    let (dir_ipad, dir_mac, dir_third) = (TempDir::new()?, TempDir::new()?, TempDir::new()?);
    let mut server = MockDocSyncServer::default();
    let uid = UserId::new(USER)?;
    let smk = [0xA5_u8; 32];

    let mut ipad = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    ipad.open_user_store(dir_ipad.path().join("flightdeck-user.redb"))?;
    seed_ipad_and_push(&dir_ipad, &mut ipad, &mut server, &uid, smk)?;

    let mut third = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    third.open_user_store(dir_third.path().join("flightdeck-user.redb"))?;
    let probe_out = exchange_one(&mut third, &mut server, "fleet", "bootstrap_probe", T0 + 10)?;
    assert_eq!(
        probe_out.get("action_required").and_then(Value::as_str),
        Some("import_smk")
    );
    assert!(
        probe_out
            .get("remote_key_id")
            .and_then(Value::as_str)
            .is_some_and(|s| s.len() == 16)
    );
    assert!(
        third
            .build_doc_sync_push_wire_json(USER, "fleet", "sync", false)
            .is_err()
    );

    verify_mac_sync_and_atc_isolation(&dir_ipad, &dir_mac, &mut ipad, &mut server, &uid, smk)
}

fn verify_mac_sync_and_atc_isolation(
    dir_ipad: &TempDir,
    dir_mac: &TempDir,
    ipad: &mut FlightDeckSession,
    server: &mut MockDocSyncServer,
    uid: &UserId,
    smk: [u8; 32],
) -> R {
    let mut mac = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    mac.open_user_store(dir_mac.path().join("flightdeck-user.redb"))?;
    mac.set_doc_sync_master_key(smk);
    for doc_id in ["profile", "fleet", "plans"] {
        assert_eq!(
            exchange_one(&mut mac, server, doc_id, "sync", T0 + 15)?
                .get("changed")
                .and_then(Value::as_bool),
            Some(true)
        );
    }

    let mac_repo = UserStoreFplRepo::open_in_dir(dir_mac.path())?;
    assert_eq!(
        mac_repo
            .load_pilot_profile(uid)?
            .map(|p| p.contact.full_name),
        Some("Grace Hopper".to_owned())
    );
    assert_eq!(
        mac_repo
            .list_vehicles(uid)?
            .first()
            .map(|v| v.identity.registration.as_str()),
        Some("N172GH")
    );
    let mut mac_plan = mac_repo
        .list_plans(uid)?
        .into_iter()
        .next()
        .ok_or("missing mac plan")?;
    assert_eq!(mac_plan.filing, FilingState::Draft);
    assert_eq!(mac_plan.dc_frz_call, None);

    mac_plan.plan.departure = Some(AerodromeLocation::parse("KTEB")?);
    mac_repo.upsert_plan(mac_plan)?;
    let _ = exchange_one(&mut mac, server, "plans", "sync", T0 + 20)?;
    assert_eq!(
        exchange_one(ipad, server, "plans", "sync", T0 + 25)?
            .get("changed")
            .and_then(Value::as_bool),
        Some(true)
    );

    let ipad_plan = UserStoreFplRepo::open_in_dir(dir_ipad.path())?
        .list_plans(uid)?
        .into_iter()
        .next()
        .ok_or("missing ipad plan")?;
    assert_eq!(
        ipad_plan.plan.departure.as_ref().map(ToString::to_string),
        Some("KTEB".to_owned())
    );
    assert_eq!(ipad_plan.filing.remote_status(), Some(FilingStatus::Active));
    let provider_id = match &ipad_plan.filing {
        FilingState::Filed(meta) => Some(meta.provider_plan_id.as_str()),
        FilingState::Draft => None,
    };
    assert_eq!(provider_id, Some("FS21-ACTIVE-77"));
    let call = ipad_plan.dc_frz_call.as_ref().ok_or("the call was lost")?;
    assert_ne!(call.message, ipad_plan.plan.dc_frz_message());
    Ok(())
}

#[test]
fn crdt_sync_preserves_bracket_and_brace_strings_and_arrays() -> R {
    let (dir_a, dir_b) = (TempDir::new()?, TempDir::new()?);
    let mut server = MockDocSyncServer::default();
    let uid = UserId::new(USER)?;
    let smk = [0x6E_u8; 32];

    let mut dev_a = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    dev_a.open_user_store(dir_a.path().join("flightdeck-user.redb"))?;
    dev_a.set_doc_sync_master_key(smk);
    let mut dev_b = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    dev_b.open_user_store(dir_b.path().join("flightdeck-user.redb"))?;
    dev_b.set_doc_sync_master_key(smk);

    let mut pilot = PilotProfile::new(uid.clone());
    pilot.contact = PilotContact {
        full_name: "[123]".to_owned(),
        phone: "{test}".to_owned(),
        home_base: "{VFR}".to_owned(),
        home_base_phone: None,
    };
    let mut vehicle = sample_vehicle(&uid, "N456BR", 9.0)?;
    vehicle.display_name = "{VFR}".to_owned();
    vehicle.field18_defaults.pbn = vec!["A1".to_owned(), "B2".to_owned()];

    let repo_a = UserStoreFplRepo::open_in_dir(dir_a.path())?;
    repo_a.save_pilot_profile(&pilot)?;
    repo_a.upsert_vehicle(vehicle)?;

    for doc_id in ["profile", "fleet"] {
        let _ = exchange_one(&mut dev_a, &mut server, doc_id, "sync", T0)?;
        let _ = exchange_one(&mut dev_b, &mut server, doc_id, "sync", T0 + 1)?;
    }

    let repo_b = UserStoreFplRepo::open_in_dir(dir_b.path())?;
    let loaded_pilot = repo_b
        .load_pilot_profile(&uid)?
        .ok_or("missing synced pilot")?;
    assert_eq!(loaded_pilot.contact.full_name, "[123]");
    assert_eq!(loaded_pilot.contact.phone, "{test}");
    assert_eq!(loaded_pilot.contact.home_base, "{VFR}");

    let loaded_vehicle = repo_b
        .list_vehicles(&uid)?
        .into_iter()
        .next()
        .ok_or("missing synced vehicle")?;
    assert_eq!(loaded_vehicle.display_name, "{VFR}");
    assert_eq!(loaded_vehicle.field18_defaults.pbn, vec!["A1", "B2"]);
    Ok(())
}

#[test]
fn e2ee_delete_all_vehicles_converges_to_empty_without_resurrection() -> R {
    let (dir_a, dir_b) = (TempDir::new()?, TempDir::new()?);
    let mut server = MockDocSyncServer::default();
    let uid = UserId::new(USER)?;
    let smk = [0x3C_u8; 32];

    let mut dev_a = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    dev_a.open_user_store(dir_a.path().join("flightdeck-user.redb"))?;
    dev_a.set_doc_sync_master_key(smk);
    let mut dev_b = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    dev_b.open_user_store(dir_b.path().join("flightdeck-user.redb"))?;
    dev_b.set_doc_sync_master_key(smk);

    let mut v1 = sample_vehicle(&uid, "N172SP", 9.0)?;
    v1.id = VehicleId::new("v-n172sp")?;
    let mut v2 = sample_vehicle(&uid, "N918SK", 9.2)?;
    v2.id = VehicleId::new("v-n918sk")?;
    v2.is_default = false;
    let repo_a = UserStoreFplRepo::open_in_dir(dir_a.path())?;
    repo_a.upsert_vehicle(v1.clone())?;
    repo_a.upsert_vehicle(v2.clone())?;
    let _ = exchange_one(&mut dev_a, &mut server, "fleet", "sync", T0)?;
    let _ = exchange_one(&mut dev_b, &mut server, "fleet", "sync", T0 + 1)?;
    let repo_b = UserStoreFplRepo::open_in_dir(dir_b.path())?;
    assert_eq!(repo_b.list_vehicles(&uid)?.len(), 2);

    repo_a.delete_vehicle(&uid, &v1.id)?;
    repo_a.delete_vehicle(&uid, &v2.id)?;
    assert!(repo_a.list_vehicles(&uid)?.is_empty());
    let _ = exchange_one(&mut dev_a, &mut server, "fleet", "sync", T0 + 2)?;
    let pull_b = exchange_one(&mut dev_b, &mut server, "fleet", "sync", T0 + 3)?;
    assert_eq!(pull_b.get("changed").and_then(Value::as_bool), Some(true));
    assert!(repo_b.list_vehicles(&uid)?.is_empty());

    // Reopen repos and run another round-trip to confirm tombstones prevent resurrection.
    drop((repo_a, repo_b));
    let _ = exchange_one(&mut dev_a, &mut server, "fleet", "sync", T0 + 4)?;
    let _ = exchange_one(&mut dev_b, &mut server, "fleet", "sync", T0 + 5)?;
    assert!(
        UserStoreFplRepo::open_in_dir(dir_a.path())?
            .list_vehicles(&uid)?
            .is_empty()
    );
    assert!(
        UserStoreFplRepo::open_in_dir(dir_b.path())?
            .list_vehicles(&uid)?
            .is_empty()
    );
    Ok(())
}
