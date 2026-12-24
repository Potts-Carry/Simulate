#![allow(missing_docs)]

use flightdeck_core::{
    FlightDeckSession, FlightRecord, FlightStatus, PlanetaryReference, UserStoreFplRepo,
};
use icao_fpl::JsonDirStore;
use icao_fpl::icao::{AerodromeLocation, CruisingLevel, FlightRules};
use icao_fpl::identity::{PilotContact, PilotProfile, UserId};
use icao_fpl::lifecycle::{ArtccCutoffGroup, FiledPlanMeta, FilingState, FilingStatus};
use icao_fpl::plan::{FlightPlanRecord, PlanId};
use icao_fpl::traits::{AircraftStore, FlightPlanStore, PilotProfileStore};
use icao_fpl::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, Field18Defaults, SurvivalAndAppearance, UserVehicle,
    VehicleId, VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};
use tempfile::TempDir;

type R = Result<(), Box<dyn std::error::Error>>;

const T0: i64 = 1_780_000_000;

fn sample_vehicle(uid: &UserId) -> Result<UserVehicle, Box<dyn std::error::Error>> {
    let perf = VehiclePerformance {
        default_flight_rules: FlightRules::Ifr,
        default_level: CruisingLevel::AltitudeHundredsFt(90),
        ..VehiclePerformance::default()
    };
    Ok(UserVehicle {
        id: VehicleId::new("v-c172")?,
        owner_user_id: uid.clone(),
        display_name: "Skyhawk N172SP".to_owned(),
        is_default: true,
        identity: VehicleIdentity {
            registration: "N172SP".to_owned(),
            default_callsign: None,
            aircraft_type: AircraftTypeDesignator::Icao("C172".to_owned()),
            wake_turbulence: WakeTurbulenceCategory::Light,
            icao24_hex: None,
            home_base: Some("KCDW".to_owned()),
        },
        avionics: AvionicsEquipment::default(),
        field18_defaults: Field18Defaults::default(),
        sar: SurvivalAndAppearance {
            color_and_markings: "WHITE:BLUE".to_owned(),
            ..SurvivalAndAppearance::default()
        },
        performance: perf,
    })
}

fn sample_active_plan(
    uid: &UserId,
    vehicle: &UserVehicle,
    pilot: &PilotProfile,
) -> Result<FlightPlanRecord, Box<dyn std::error::Error>> {
    let mut rec =
        FlightPlanRecord::new_draft(PlanId::new("flt-active")?, uid.clone(), vehicle, pilot, T0);
    rec.plan.departure = Some(AerodromeLocation::parse("KCDW")?);
    rec.plan.destination = Some(AerodromeLocation::parse("KBOS")?);
    let snapshot = Box::new(rec.plan.clone());
    rec.filing = FilingState::Filed(FiledPlanMeta {
        provider_plan_id: "FS21-9988".to_owned(),
        status: FilingStatus::Active,
        filed_rules: FlightRules::Ifr,
        artcc_group: ArtccCutoffGroup::default(),
        atc_controlled: true,
        beacon_code: Some("4521".to_owned()),
        actual_departure_utc: Some(T0 + 600),
        close_arrival_location: None,
        sar_active: false,
        filed_at_unix: T0,
        sent_to_atc_at_unix: Some(T0),
        server_version: 2,
        version_stamp: Some("20261218000000001".to_owned()),
        last_synced_snapshot: snapshot,
        active_alerts: Vec::new(),
        last_coded_messages: Vec::new(),
    });
    Ok(rec)
}

#[test]
fn user_store_fpl_migrates_legacy_json_dir_and_isolates_atc_filing_status() -> R {
    let dir = TempDir::new()?;
    let uid = UserId::new("pilot-01")?;
    let mut pilot = PilotProfile::new(uid.clone());
    pilot.contact = PilotContact {
        full_name: "Ada Lovelace".to_owned(),
        phone: "555-0199".to_owned(),
        home_base: "KCDW".to_owned(),
        home_base_phone: None,
    };
    let vehicle = sample_vehicle(&uid)?;
    let plan = sample_active_plan(&uid, &vehicle, &pilot)?;

    // Seed legacy JsonDirStore files first.
    let legacy = JsonDirStore::new(dir.path());
    legacy.save_pilot_profile(&pilot)?;
    legacy.upsert_vehicle(vehicle)?;
    legacy.upsert_plan(plan)?;

    // Open UserStoreFplRepo on the same directory: auto-migrates once into flightdeck-user.redb.
    let repo = UserStoreFplRepo::open_in_dir(dir.path())?;
    assert_eq!(
        repo.load_pilot_profile(&uid)?.map(|p| p.contact.full_name),
        Some("Ada Lovelace".to_owned())
    );
    assert_eq!(repo.list_vehicles(&uid)?.len(), 1);
    let loaded_plans = repo.list_plans(&uid)?;
    let loaded_plan = loaded_plans.first().ok_or("missing migrated plan")?;
    assert_eq!(
        loaded_plan.filing.remote_status(),
        Some(FilingStatus::Active)
    );

    // Verify safety red line: draft payload in `fpl_drafts` has ZERO ATC filing status;
    // authoritative `FilingState::Active` lives exclusively in `local_only_state("atc_filing_status", ...)`.
    let drafts_bytes = repo
        .store()
        .get_local_state("fpl_drafts", &format!("{}:plans", uid.storage_slug()))?
        .ok_or("missing fpl_drafts plans")?;
    let drafts_text = String::from_utf8(drafts_bytes)?;
    assert!(!drafts_text.contains("FS21-9988"));
    assert!(!drafts_text.contains("ACTIVE"));

    let filing_bytes = repo
        .store()
        .get_local_state(
            "atc_filing_status",
            &format!("{}:flt-active", uid.storage_slug()),
        )?
        .ok_or("missing atc_filing_status entry")?;
    let filing_text = String::from_utf8(filing_bytes)?;
    assert!(filing_text.contains("ACTIVE"));
    assert!(filing_text.contains("FS21-9988"));

    Ok(())
}

#[test]
fn a_call_to_washington_center_is_kept_apart_from_the_draft_and_goes_with_the_plan() -> R {
    let dir = TempDir::new()?;
    let uid = UserId::new("pilot-frz")?;
    let pilot = PilotProfile::new(uid.clone());
    let vehicle = sample_vehicle(&uid)?;
    let repo = UserStoreFplRepo::open_in_dir(dir.path())?;
    let mut plan = sample_active_plan(&uid, &vehicle, &pilot)?;
    plan.filing = FilingState::Draft;
    plan.plan.destination = Some(AerodromeLocation::parse("KCGS")?);
    plan.confirm_dc_frz_call(T0 + 60);
    let call = plan.dc_frz_call.clone();
    assert!(call.is_some());

    repo.upsert_plan(plan.clone())?;
    let stored = repo.get_plan(&uid, &plan.id)?.ok_or("missing plan")?;
    assert_eq!(stored.dc_frz_call, call);
    assert_eq!(repo.list_plans(&uid)?.first(), Some(&stored));
    let drafts = repo
        .store()
        .get_local_state("fpl_drafts", &format!("{}:plans", uid.storage_slug()))?
        .ok_or("missing fpl_drafts plans")?;
    assert!(!String::from_utf8(drafts)?.contains("confirmed_at_unix"));

    plan.dc_frz_call = None;
    repo.upsert_plan(plan.clone())?;
    let cleared = repo.get_plan(&uid, &plan.id)?.ok_or("missing plan")?;
    assert_eq!(cleared.dc_frz_call, None);

    // A plan that comes back under the same name must not come back as called in.
    plan.confirm_dc_frz_call(T0 + 120);
    repo.upsert_plan(plan.clone())?;
    assert!(repo.delete_plan_raw(&uid, &plan.id)?);
    let key = format!("{}:flt-active", uid.storage_slug());
    assert_eq!(repo.store().get_local_state("dc_frz_call", &key)?, None);
    Ok(())
}

#[test]
fn flight_store_and_local_state_persist_across_session_restart() -> R {
    let dir = TempDir::new()?;
    let db_path = dir.path().join("flightdeck-user.redb");

    {
        let mut s1 = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
        s1.open_user_store(&db_path)?;
        let rec_json = serde_json::to_string(&FlightRecord {
            id: "flt-usr-1".to_owned(),
            departure: Some("KCDW".to_owned()),
            destination: Some("KEWR".to_owned()),
            route_string: "KCDW DCT KEWR".to_owned(),
            status: FlightStatus::Active,
            ..FlightRecord::default()
        })?;
        let _ = s1.upsert_flight_json(&rec_json)?;
        assert!(s1.bind_flight_briefing("flt-usr-1", "brf-xyz"));
        s1.user_local_state_put(
            "pack_manifest",
            "custom_ipfs_gateway_v1",
            b"https://gw.example/ipfs".to_vec(),
        )?;
    }

    {
        let mut s2 = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
        s2.open_user_store(&db_path)?;
        let json: serde_json::Value = serde_json::from_str(&s2.flight_store_json())?;
        assert_eq!(json["active_flight_id"].as_str(), Some("flt-usr-1"));
        assert_eq!(json["flights"][0]["briefing_id"].as_str(), Some("brf-xyz"));
        assert_eq!(
            s2.user_local_state_get("pack_manifest", "custom_ipfs_gateway_v1"),
            Some(b"https://gw.example/ipfs".to_vec())
        );
    }

    Ok(())
}
