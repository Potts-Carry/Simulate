//! Verification tests for idiomatic store/provider traits, async FilingProvider, and Sans-I/O protocol.

use core::future::Future;
use core::pin::pin;
use core::task::{Context, Poll, Waker};

use icao_fpl::alerts::{FlightPlanAlert, FlightPlanAlertKind};
use icao_fpl::error::FplError;
use icao_fpl::icao::{AerodromeLocation, DurationHm, FlightRules};
use icao_fpl::identity::{AuthSessionGate, PilotContact, PilotProfile, UserId};
use icao_fpl::lifecycle::FilingStatus;
use icao_fpl::mock::MockFilingService;
use icao_fpl::plan::{DepartureSchedule, FlightPlanRecord, PlanId};
use icao_fpl::policy::FaaFssPolicy;
use icao_fpl::protocol::{
    FilingCommand, HttpMethod, WireResponse, apply_wire_response, prepare_wire_request,
};
use icao_fpl::store::JsonDirStore;
use icao_fpl::traits::{AircraftStore, FilingProvider, FlightPlanStore, PilotProfileStore};
use icao_fpl::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, Field18Defaults, SurvivalAndAppearance, UserVehicle,
    VehicleId, VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};

const T0: i64 = 1_700_000_000;

fn poll_ready_now<F: Future>(fut: F) -> Option<F::Output> {
    let mut cx = Context::from_waker(Waker::noop());
    let mut pinned = pin!(fut);
    match pinned.as_mut().poll(&mut cx) {
        Poll::Ready(out) => Some(out),
        Poll::Pending => None,
    }
}

fn proto_fixture()
-> Result<(UserId, UserVehicle, PilotProfile, FlightPlanRecord), Box<dyn std::error::Error>> {
    let uid = UserId::new("u-proto")?;
    let vehicle = UserVehicle {
        id: VehicleId::new("v-proto")?,
        owner_user_id: uid.clone(),
        display_name: "Skyhawk".to_owned(),
        is_default: true,
        identity: VehicleIdentity {
            registration: "N172SP".to_owned(),
            default_callsign: None,
            aircraft_type: AircraftTypeDesignator::Icao("C172".to_owned()),
            wake_turbulence: WakeTurbulenceCategory::Light,
            icao24_hex: None,
            home_base: None,
        },
        avionics: AvionicsEquipment::default(),
        field18_defaults: Field18Defaults::default(),
        sar: SurvivalAndAppearance {
            color_and_markings: "WHITE:BLUE".to_owned(),
            ..SurvivalAndAppearance::default()
        },
        performance: VehiclePerformance::default(),
    };
    let mut pilot = PilotProfile::new(uid.clone());
    pilot.contact = PilotContact {
        full_name: "Proto Pilot".to_owned(),
        phone: "555-1000".to_owned(),
        home_base: "N51".to_owned(),
        home_base_phone: None,
    };
    let mut rec =
        FlightPlanRecord::new_draft(PlanId::new("proto-1")?, uid.clone(), &vehicle, &pilot, T0);
    rec.plan.departure = Some(AerodromeLocation::parse("N51")?);
    rec.plan.destination = Some(AerodromeLocation::parse("KDOV")?);
    rec.plan.departure_schedule = DepartureSchedule::from_minutes_from_now(T0, 30, 0, "UTC");
    rec.plan.route_raw = "DCT".to_owned();
    rec.plan.total_eet = Some(DurationHm::from_hm(1, 0));
    rec.plan.supplementary.fuel_endurance = Some(DurationHm::from_hm(4, 0));
    rec.plan.supplementary.persons_on_board = "2".to_owned();
    Ok((uid, vehicle, pilot, rec))
}

#[test]
fn traits_stores_and_async_filing_provider() {
    let dir = std::env::temp_dir().join(format!("icao-fpl-proto-{T0}"));
    drop(std::fs::remove_dir_all(&dir));
    let store = JsonDirStore::new(&dir);
    let (uid, vehicle, pilot, draft) = proto_fixture().unwrap();
    store.save_pilot_profile(&pilot).unwrap();
    assert_eq!(store.load_pilot_profile(&uid).unwrap(), Some(pilot));
    let list = store.upsert_vehicle(vehicle.clone()).unwrap();
    assert_eq!(list.len(), 1);
    store.set_default_vehicle(&uid, &vehicle.id).unwrap();
    store.upsert_plan(draft.clone()).unwrap();
    assert_eq!(store.list_plans(&uid).unwrap().len(), 1);

    let mut mock = MockFilingService::default();
    let meta = poll_ready_now(mock.file_plan(&uid, &draft.plan, T0))
        .unwrap()
        .unwrap();
    let fetched = poll_ready_now(mock.fetch_plan(&uid, &meta.provider_plan_id, T0 + 10))
        .unwrap()
        .unwrap();
    assert_eq!(fetched.1.provider_plan_id, meta.provider_plan_id);
    drop(std::fs::remove_dir_all(&dir));
}

#[test]
fn sans_io_protocol_file_and_c18_prewire_gate() {
    let (uid, _v, _p, draft) = proto_fixture().unwrap();
    let policy = FaaFssPolicy::default();
    let file_cmd = FilingCommand::File {
        record: Box::new(draft.clone()),
    };
    assert!(matches!(
        prepare_wire_request(&file_cmd, &AuthSessionGate::SignedOut, &policy, T0),
        Err(FplError::Auth(_))
    ));

    let gate = AuthSessionGate::Authenticated {
        user_id: uid,
        expires_at_unix: Some(T0 + 3600),
    };
    let req = prepare_wire_request(&file_cmd, &gate, &policy, T0).unwrap();
    assert_eq!(req.method, HttpMethod::Post);
    assert_eq!(req.path, "v1/fpl/file");
    let body = req.body.unwrap();
    let icao = &body["icaoFlightPlan"];
    assert_eq!(icao["aircraftEquipment"], "SG");
    assert_eq!(icao["surveillanceEquipment"], "C");
    assert!(icao["pilotData"].as_str().unwrap().contains("Proto Pilot"));

    let filed = apply_wire_response(
        &draft,
        &file_cmd,
        WireResponse::Filed {
            provider_plan_id: "FS-500".to_owned(),
            beacon_code: Some("4321".to_owned()),
            server_version: Some(1),
            sent_to_atc_at_unix: None,
            status: None,
            version_stamp: Some("20261215120000000".to_owned()),
            coded_messages: Vec::new(),
        },
        &policy,
        T0,
    )
    .unwrap();

    let mut bad_rules = filed.plan.clone();
    bad_rules.flight_rules = FlightRules::Ifr;
    assert!(
        prepare_wire_request(
            &FilingCommand::Amend {
                record: Box::new(filed),
                proposed_plan: Box::new(bad_rules),
            },
            &gate,
            &policy,
            T0 + 60,
        )
        .is_err()
    );
}

#[test]
fn sans_io_protocol_fetch_reconciles_external_amendment_and_alerts() {
    let (uid, _v, _p, draft) = proto_fixture().unwrap();
    let policy = FaaFssPolicy::default();
    let gate = AuthSessionGate::Authenticated {
        user_id: uid,
        expires_at_unix: Some(T0 + 3600),
    };
    let file_cmd = FilingCommand::File {
        record: Box::new(draft.clone()),
    };
    let filed = apply_wire_response(
        &draft,
        &file_cmd,
        WireResponse::Filed {
            provider_plan_id: "FS-500".to_owned(),
            beacon_code: Some("4321".to_owned()),
            server_version: Some(1),
            sent_to_atc_at_unix: None,
            status: None,
            version_stamp: Some("20261215120000000".to_owned()),
            coded_messages: Vec::new(),
        },
        &policy,
        T0,
    )
    .unwrap();

    let mut local_edited = filed.clone();
    local_edited.plan.supplementary.persons_on_board = "4".to_owned();
    let fetch_cmd = FilingCommand::Fetch {
        record: Box::new(local_edited.clone()),
    };
    let fetch_req = prepare_wire_request(&fetch_cmd, &gate, &policy, T0 + 120).unwrap();
    assert_eq!(fetch_req.method, HttpMethod::Get);
    assert_eq!(fetch_req.path, "v1/fpl/plans/FS-500");
    assert!(fetch_req.body.is_none());
    let mut remote = filed.plan.clone();
    remote.route_raw = "SBJ V3 MXE".to_owned();
    let synced = apply_wire_response(
        &local_edited,
        &fetch_cmd,
        WireResponse::Fetched {
            remote_plan: Some(Box::new(remote)),
            icao_flight_plan: None,
            status: FilingStatus::Proposed,
            atc_controlled: false,
            beacon_code: Some("4321".to_owned()),
            server_version: 2,
            version_stamp: Some("20261215120200000".to_owned()),
            actual_departure_utc_unix: None,
            sent_to_atc_at_unix: None,
            alerts: vec![FlightPlanAlert {
                alert_id: "A-1".to_owned(),
                provider_plan_id: "FS-500".to_owned(),
                kind: FlightPlanAlertKind::Tfr,
                summary: "TFR alert".to_owned(),
                raw_text: None,
                received_at_unix: T0 + 120,
            }],
        },
        &policy,
        T0 + 120,
    )
    .unwrap();
    assert_eq!(synced.plan.route_raw, "SBJ V3 MXE");
    assert_eq!(synced.plan.supplementary.persons_on_board, "4");
}
