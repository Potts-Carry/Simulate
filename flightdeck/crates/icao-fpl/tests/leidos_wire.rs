//! Leidos FFSP wire format (relay `v1/fpl/*`): plan fields out and back, and replies that Flight
//! Service accepted are installed even when the local rules would now refuse them.

use icao_fpl::icao::{AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm};
use icao_fpl::identity::{PilotContact, PilotProfile, UserId};
use icao_fpl::lifecycle::{FilingState, FilingStatus};
use icao_fpl::plan::{DepartureSchedule, FlightPlanRecord, PlanId};
use icao_fpl::policy::{FaaFssPolicy, FilingPolicy};
use icao_fpl::protocol::leidos_fields::{
    from_leidos_fields, leidos_instant, parse_duration, parse_instant, to_leidos_fields,
};
use icao_fpl::protocol::{FilingCommand, WireResponse, apply_wire_response};
use icao_fpl::vehicle::{
    Adsb1090Code, AircraftTypeDesignator, AvionicsEquipment, ComNavCode, EquipmentToggle,
    Field18Defaults, SurvivalAndAppearance, TransponderCode, UserVehicle, VehicleId,
    VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};
use icao_fpl::viewmodel::{VehicleEditorAction, VehicleEditorState};
use serde_json::{Value, json};

type R<T = ()> = Result<T, Box<dyn std::error::Error>>;

const T0: i64 = 1_797_000_000;

fn draft() -> R<FlightPlanRecord> {
    let uid = UserId::new("u-wire")?;
    let vehicle = UserVehicle {
        id: VehicleId::new("v-wire")?,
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
            color_and_markings: "WHITE/BLUE".to_owned(),
            ..SurvivalAndAppearance::default()
        },
        performance: VehiclePerformance::default(),
    };
    let mut pilot = PilotProfile::new(uid.clone());
    pilot.contact = PilotContact {
        full_name: "Wire Pilot".to_owned(),
        phone: "555-2000".to_owned(),
        home_base: "N51".to_owned(),
        home_base_phone: None,
    };
    let mut rec = FlightPlanRecord::new_draft(PlanId::new("w-1")?, uid, &vehicle, &pilot, T0);
    rec.plan.departure = Some(AerodromeLocation::parse("N51")?);
    rec.plan.destination = Some(AerodromeLocation::parse("KDOV")?);
    rec.plan.departure_schedule = DepartureSchedule::from_minutes_from_now(T0, 30, 0, "UTC");
    rec.plan.route_raw = "DCT".to_owned();
    rec.plan.cruising_speed = CruisingSpeed::Knots(110);
    rec.plan.cruising_level = CruisingLevel::AltitudeHundredsFt(45);
    rec.plan.total_eet = Some(DurationHm::from_hm(1, 15));
    rec.plan.supplementary.fuel_endurance = Some(DurationHm::from_hm(4, 0));
    rec.plan.supplementary.persons_on_board = "2".to_owned();
    Ok(rec)
}

#[test]
fn outbound_fields_use_leidos_names_and_formats() -> R {
    let rec = draft()?;
    let m = to_leidos_fields(&rec.plan, T0);
    assert_eq!(m["flightRules"], "VFR");
    assert_eq!(m["aircraftIdentifier"], "N172SP");
    assert_eq!(m["aircraftType"], "C172");
    assert_eq!(m["wakeTurbulence"], "LIGHT");
    assert_eq!(m["departure"], "N51");
    assert_eq!(m["destination"], "KDOV");
    assert_eq!(m["speedKnots"], "110");
    assert_eq!(m["altitudeTypeA"], "45");
    assert_eq!(m["flightDuration"], "PT1H15M");
    assert_eq!(m["fuelOnBoard"], "PT4H");
    assert_eq!(m["peopleOnBoard"], "2");
    assert_eq!(m["aircraftColor"], "WHITE/BLUE");
    assert_eq!(m["departureInstant"], leidos_instant(T0 + 30 * 60));
    assert!(
        m["pilotData"]
            .as_str()
            .is_some_and(|p| p.contains("Wire Pilot"))
    );
    // Every value is a string: the relay form-encodes them as they are.
    assert!(m.values().all(Value::is_string));
    Ok(())
}

#[test]
fn the_route_goes_out_with_its_direct_legs_and_comes_back_as_the_pilot_wrote_it() -> R {
    let mut rec = draft()?;
    rec.plan.route_raw = "sbj V3 MXE ENO".to_owned();
    let out = Value::Object(to_leidos_fields(&rec.plan, T0));
    assert_eq!(out["route"], "SBJ V3 MXE DCT ENO");
    let back = from_leidos_fields(&out, &rec.plan);
    assert_eq!(back.route_raw, rec.plan.route_raw);

    let mut changed = out;
    changed["route"] = json!("SBJ V3 MXE DCT DQO");
    let back = from_leidos_fields(&changed, &rec.plan);
    assert_eq!(back.route_raw, "SBJ V3 MXE DCT DQO");
    Ok(())
}

#[test]
fn a_route_that_is_too_long_with_its_direct_legs_is_not_filed() -> R {
    let mut rec = draft()?;
    let is_too_long = |rec: &FlightPlanRecord| {
        let issues = FaaFssPolicy::default().validate(&rec.plan, T0);
        issues.iter().any(|i| i.code == "filed_route_too_long")
    };
    rec.plan.route_raw = ["SBJ MXE"; 35].join(" ");
    assert!(!is_too_long(&rec));
    rec.plan.route_raw = ["SBJ MXE"; 36].join(" ");
    assert!(is_too_long(&rec));
    Ok(())
}

#[test]
fn inbound_fields_round_trip_and_keep_what_leidos_did_not_send() -> R {
    let rec = draft()?;
    let mut out = Value::Object(to_leidos_fields(&rec.plan, T0));
    out["route"] = json!("SBJ V3 MXE");
    out["speedKnots"] = json!(120);
    let back = from_leidos_fields(&out, &rec.plan);
    assert_eq!(back.route_raw, "SBJ V3 MXE");
    assert_eq!(back.cruising_speed, CruisingSpeed::Knots(120));
    assert_eq!(back.cruising_level, rec.plan.cruising_level);
    assert_eq!(back.total_eet, rec.plan.total_eet);
    assert_eq!(
        back.supplementary.fuel_endurance,
        rec.plan.supplementary.fuel_endurance
    );
    assert_eq!(back.pilot_data, rec.plan.pilot_data);
    // Nested speed/altitude and an airport object, as Leidos' retrieve reply may send them.
    let nested = json!({
        "speed": {"speedKnots": "95"},
        "altitude": {"altitudeTypeA": 65},
        "destination": {"locationIdentifier": "KILG"},
        "departureInstant": "2026-12-17T15:00:00.000+0000",
    });
    let back = from_leidos_fields(&nested, &rec.plan);
    assert_eq!(back.cruising_speed, CruisingSpeed::Knots(95));
    assert_eq!(back.cruising_level, CruisingLevel::AltitudeHundredsFt(65));
    assert_eq!(back.destination.as_ref().map(|d| d.as_str()), Some("KILG"));
    assert_eq!(
        back.departure_schedule.departure_utc_unix,
        parse_instant("2026-12-17T15:00:00Z")
    );
    assert_eq!(back.route_raw, rec.plan.route_raw);
    Ok(())
}

#[test]
fn instants_and_durations_parse() -> R {
    assert_eq!(parse_instant(&leidos_instant(T0)), Some(T0));
    assert_eq!(
        parse_instant("2026-12-17T10:00-05:00"),
        parse_instant("2026-12-17T15:00:00Z")
    );
    assert_eq!(parse_instant("bad"), None);
    assert_eq!(parse_duration("PT2H").map(|d| d.total_minutes), Some(120));
    assert_eq!(parse_duration("PT45M").map(|d| d.total_minutes), Some(45));
    assert_eq!(parse_duration("PT1H75M"), None);
    Ok(())
}

#[test]
fn accepted_filing_is_installed_after_the_departure_time_passed() -> R {
    let policy = FaaFssPolicy::default();
    let rec = draft()?;
    let cmd = FilingCommand::File {
        record: Box::new(rec.clone()),
    };
    // The reply arrives two hours later: departure is in the past and local validation would now
    // refuse the plan. Flight Service has filed it; the identifier must not be lost.
    let reply: WireResponse = serde_json::from_value(json!({
        "kind": "filed",
        "flightIdentifier": "11_22_33",
        "versionStamp": "20261215120000000",
        "status": "PROPOSED",
    }))?;
    let filed = apply_wire_response(&rec, &cmd, reply, &policy, T0 + 2 * 3600)?;
    let FilingState::Filed(meta) = &filed.filing else {
        return Err("not filed".into());
    };
    assert_eq!(meta.provider_plan_id, "11_22_33");
    assert_eq!(meta.version_stamp.as_deref(), Some("20261215120000000"));
    assert_eq!(meta.status, FilingStatus::Proposed);

    // Same for an activation reply that arrives after the 30-minute activation window.
    let act = FilingCommand::Activate {
        record: Box::new(filed.clone()),
        departure_utc_unix: T0 + 30 * 60,
    };
    let reply: WireResponse = serde_json::from_value(json!({
        "kind": "transitioned",
        "status": "ACTIVE",
        "versionStamp": "20261215123000000",
        "beaconCode": "4521",
    }))?;
    let active = apply_wire_response(&filed, &act, reply, &policy, T0 + 3 * 3600)?;
    let FilingState::Filed(meta) = &active.filing else {
        return Err("not filed".into());
    };
    assert_eq!(meta.status, FilingStatus::Active);
    assert_eq!(meta.beacon_code.as_deref(), Some("4521"));
    assert_eq!(meta.version_stamp.as_deref(), Some("20261215123000000"));
    assert_eq!(meta.actual_departure_utc, Some(T0 + 30 * 60));
    Ok(())
}

#[test]
fn fetch_reads_leidos_copy_and_merges_local_edits() -> R {
    let policy = FaaFssPolicy::default();
    let rec = draft()?;
    let cmd = FilingCommand::File {
        record: Box::new(rec.clone()),
    };
    let filed = apply_wire_response(
        &rec,
        &cmd,
        serde_json::from_value(
            json!({"kind": "filed", "flightIdentifier": "1_2_3", "versionStamp": "20261215120000000"}),
        )?,
        &policy,
        T0,
    )?;
    let mut local = filed.clone();
    local.plan.supplementary.persons_on_board = "3".to_owned();
    let fetch = FilingCommand::Fetch {
        record: Box::new(local.clone()),
    };
    let mut leidos = Value::Object(to_leidos_fields(&filed.plan, T0));
    leidos["route"] = json!("SBJ V3 MXE");
    let reply: WireResponse = serde_json::from_value(json!({
        "kind": "fetched",
        "icaoFlightPlan": leidos,
        "status": "PROPOSED",
        "atcControlled": false,
        "versionStamp": "20261215121500000",
    }))?;
    let synced = apply_wire_response(&local, &fetch, reply, &policy, T0 + 60)?;
    assert_eq!(synced.plan.route_raw, "SBJ V3 MXE");
    assert_eq!(synced.plan.supplementary.persons_on_board, "3");
    let FilingState::Filed(meta) = &synced.filing else {
        return Err("not filed".into());
    };
    assert_eq!(meta.version_stamp.as_deref(), Some("20261215121500000"));
    Ok(())
}

fn configure_n6017n_editor() -> R<VehicleEditorState> {
    let uid = UserId::new("u-n6017n")?;
    let base = UserVehicle {
        id: VehicleId::new("v-n6017n")?,
        owner_user_id: uid,
        display_name: "Cessna 172S".to_owned(),
        is_default: true,
        identity: VehicleIdentity {
            registration: "N6017N".to_owned(),
            default_callsign: None,
            aircraft_type: AircraftTypeDesignator::Icao("C172".to_owned()),
            wake_turbulence: WakeTurbulenceCategory::Light,
            icao24_hex: Some("A7CE50".to_owned()),
            home_base: None,
        },
        avionics: AvionicsEquipment::default(),
        field18_defaults: Field18Defaults::default(),
        sar: SurvivalAndAppearance {
            color_and_markings: "WHITE:RED".to_owned(),
            ..SurvivalAndAppearance::default()
        },
        performance: VehiclePerformance::default(),
    };
    let mut vm = VehicleEditorState::new(base);
    for (code, installed) in [
        (ComNavCode::G, false),
        (ComNavCode::B, true),
        (ComNavCode::G, true),
        (ComNavCode::Y, true),
    ] {
        vm = vm.reduce(VehicleEditorAction::SetComNavCode {
            code,
            installed,
            serviceable: true,
        });
    }
    vm = vm.reduce(VehicleEditorAction::SetTransponder {
        transponder: Some(EquipmentToggle::serviceable(TransponderCode::E)),
    });
    vm = vm.reduce(VehicleEditorAction::SetAdsb1090 {
        adsb: Some(EquipmentToggle::serviceable(Adsb1090Code::B2)),
    });
    for (tag, value) in [("SUR/", "260B"), ("PBN/", "B2C2D2"), ("PER/", "B")] {
        vm = vm.reduce(VehicleEditorAction::SetField18Default {
            tag: tag.to_owned(),
            value: value.to_owned(),
        });
    }
    Ok(vm)
}

#[test]
fn n6017n_sbgry_eb2_field18_and_adsc_wire_roundtrip() -> R {
    let vm = configure_n6017n_editor()?;
    assert!(vm.can_save, "unexpected validation issues: {:?}", vm.issues);
    assert_eq!(vm.encoded_10a_preview, "SBGRY");
    assert_eq!(vm.encoded_10b_preview, "EB2");
    assert_eq!(
        vm.encoded_field18_preview,
        "PBN/B2C2D2 SUR/260B CODE/A7CE50 PER/B"
    );

    let uid = UserId::new("u-n6017n")?;
    let mut pilot = PilotProfile::new(uid.clone());
    pilot.contact = PilotContact {
        full_name: "N6017N Pilot".to_owned(),
        phone: "555-0100".to_owned(),
        home_base: "KLNS".to_owned(),
        home_base_phone: None,
    };
    let mut rec =
        FlightPlanRecord::new_draft(PlanId::new("w-n6017n")?, uid, &vm.vehicle, &pilot, T0);
    rec.plan.departure = Some(AerodromeLocation::parse("KLNS")?);
    rec.plan.destination = Some(AerodromeLocation::parse("KDOV")?);
    rec.plan.departure_schedule = DepartureSchedule::from_minutes_from_now(T0, 30, 0, "UTC");
    rec.plan.route_raw = "DCT".to_owned();
    rec.plan.total_eet = Some(DurationHm::from_hm(1, 0));
    rec.plan.supplementary.persons_on_board = "1".to_owned();
    let issues = FaaFssPolicy::default().validate(&rec.plan, T0);
    assert!(issues.is_empty(), "policy issues: {issues:?}");

    let wire = to_leidos_fields(&rec.plan, T0);
    assert_eq!(wire["aircraftIdentifier"], "N6017N");
    assert_eq!(wire["aircraftEquipment"], "SBGRY");
    assert_eq!(wire["surveillanceEquipment"], "EB2");
    assert_eq!(wire["otherInfo"], "PBN/B2C2D2 SUR/260B CODE/A7CE50 PER/B");

    let roundtrip = from_leidos_fields(&Value::Object(wire), &rec.plan);
    assert_eq!(roundtrip.field18.pbn, vec!["B2", "C2", "D2"]);
    assert_eq!(roundtrip.field18.sur.as_deref(), Some("260B"));
    assert_eq!(roundtrip.field18.code.as_deref(), Some("A7CE50"));
    assert_eq!(roundtrip.field18.per.as_deref(), Some("B"));

    let with_adsc = vm
        .reduce(VehicleEditorAction::SetAdscFans { state: Some(true) })
        .reduce(VehicleEditorAction::SetAdscAtn { state: Some(true) });
    assert_eq!(with_adsc.encoded_10b_preview, "EB2D1G1");
    let fans_inop = with_adsc.reduce(VehicleEditorAction::SetAdscFans { state: Some(false) });
    assert_eq!(fans_inop.encoded_10b_preview, "EB2G1");
    Ok(())
}
