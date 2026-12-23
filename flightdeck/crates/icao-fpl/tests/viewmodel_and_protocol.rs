//! Integration tests for `FlightPlanFormState` clock ticks, capability explanations,
//! and authoritative relay `sent_to_atc_at_unix` + `coded_messages` handling.

use icao_fpl::icao::{
    AerodromeLocation, CruisingLevel, DurationHm, FlightRules, FlightType, Item7AircraftId,
};
use icao_fpl::identity::{AuthSessionGate, PilotContact, PilotProfile, UserId};
use icao_fpl::lifecycle::{FilingAction, FilingState, FilingStatus, apply_lifecycle_action};
use icao_fpl::plan::{DepartureSchedule, FlightPlanRecord, PlanId};
use icao_fpl::policy::FaaFssPolicy;
use icao_fpl::protocol::{CodedRelayMessage, FilingCommand, WireResponse, apply_wire_response};
use icao_fpl::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, Dinghies, Field18Defaults, SurvivalAndAppearance,
    UserVehicle, VehicleId, VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};
use icao_fpl::viewmodel::{
    ActionCapability, FlightPlanFormAction, FlightPlanFormState, FlightPlanListView,
};

type R<T = ()> = Result<T, Box<dyn std::error::Error>>;

const T0: i64 = 1_780_000_000;

fn fixture(rules: FlightRules, dep: &str, lead_minutes: i64) -> R<FlightPlanRecord> {
    let uid = UserId::new("pilot-test")?;
    let mut vehicle = UserVehicle {
        id: VehicleId::new("v-test")?,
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
    vehicle.performance.default_flight_rules = rules;
    vehicle.performance.default_level = match rules {
        FlightRules::Vfr => CruisingLevel::AltitudeHundredsFt(55),
        FlightRules::Ifr => CruisingLevel::AltitudeHundredsFt(90),
    };
    let mut pilot = PilotProfile::new(uid.clone());
    pilot.contact = PilotContact {
        full_name: "Test Pilot".to_owned(),
        phone: "555-0100".to_owned(),
        home_base: dep.to_owned(),
        home_base_phone: None,
    };
    let mut rec = FlightPlanRecord::new_draft(PlanId::new("p-test")?, uid, &vehicle, &pilot, T0);
    rec.plan.departure = Some(AerodromeLocation::parse(dep)?);
    rec.plan.destination = Some(AerodromeLocation::parse("KATL")?);
    rec.plan.departure_schedule = DepartureSchedule {
        departure_utc_unix: Some(T0 + lead_minutes * 60),
        tz_offset_minutes: 0,
        tz_label: "UTC".to_owned(),
    };
    rec.plan.route_raw = "DCT".to_owned();
    rec.plan.total_eet = Some(DurationHm::from_hm(2, 0));
    rec.plan.supplementary.fuel_endurance = Some(DurationHm::from_hm(5, 0));
    rec.plan.supplementary.persons_on_board = "2".to_owned();
    Ok(rec)
}

fn auth_gate() -> R<AuthSessionGate> {
    Ok(AuthSessionGate::Authenticated {
        user_id: UserId::new("pilot-test")?,
        expires_at_unix: Some(T0 + 86_400),
    })
}

fn cap<'a>(state: &'a FlightPlanFormState, action: &str) -> R<&'a ActionCapability> {
    state
        .capabilities
        .iter()
        .find(|c| c.action == action)
        .ok_or_else(|| format!("missing capability {action}").into())
}

fn file_ifr(dep: &str, lead_minutes: i64, id: &str, policy: &FaaFssPolicy) -> R<FlightPlanRecord> {
    let rec = apply_lifecycle_action(
        &fixture(FlightRules::Ifr, dep, lead_minutes)?,
        FilingAction::File {
            provider_plan_id: id.to_owned(),
            beacon_code: None,
        },
        policy,
        T0,
    )?;
    Ok(rec)
}

fn filed_reply(
    id: &str,
    sent_to_atc_at_unix: Option<i64>,
    coded_messages: Vec<CodedRelayMessage>,
) -> WireResponse {
    WireResponse::Filed {
        provider_plan_id: id.to_owned(),
        beacon_code: Some("4123".to_owned()),
        server_version: Some(1),
        sent_to_atc_at_unix,
        status: Some(FilingStatus::Proposed),
        version_stamp: Some("20261217120000000".to_owned()),
        coded_messages,
    }
}

#[test]
fn plan_form_init_applies_clock_tick_for_overdue_and_auto_cancel() -> R {
    let policy = FaaFssPolicy::default();
    let gate = auth_gate()?;
    let draft = fixture(FlightRules::Vfr, "N51", 15)?;
    let proposed = apply_lifecycle_action(
        &draft,
        FilingAction::File {
            provider_plan_id: "FS-C12A".to_owned(),
            beacon_code: Some("1200".to_owned()),
        },
        &policy,
        T0,
    )?;

    // ETD is T0 + 15m; at ETD + 2h, opening the form reflects CANCELLED (C-12A).
    let cancelled_form =
        FlightPlanFormState::new(proposed.clone(), gate.clone(), T0 + 15 * 60 + 2 * 3600);
    assert_eq!(
        cancelled_form.record.filing.remote_status(),
        Some(FilingStatus::Cancelled)
    );
    assert!(!cancelled_form.can_edit_flight_rules);
    assert!(!cap(&cancelled_form, "amend")?.enabled);
    assert_eq!(
        cap(&cancelled_form, "amend")?.disabled_reason.as_deref(),
        Some("Closed or cancelled plans cannot be amended.")
    );
    assert!(!cap(&cancelled_form, "cancel")?.enabled);

    // Active VFR with 2h EET activated at T0 -> ETA is T0 + 2h -> OVERDUE at ETA + 30m (C-13A, C-14A).
    let active = apply_lifecycle_action(
        &proposed,
        FilingAction::Activate {
            departure_utc_unix: T0,
        },
        &policy,
        T0,
    )?;
    let overdue_form = FlightPlanFormState::new(active, gate, T0 + 2 * 3600 + 30 * 60);
    assert_eq!(
        overdue_form.record.filing.remote_status(),
        Some(FilingStatus::Overdue)
    );
    let FilingState::Filed(meta) = &overdue_form.record.filing else {
        return Err("expected Filed".into());
    };
    assert!(meta.sar_active);
    assert!(cap(&overdue_form, "close")?.enabled);
    assert!(!cap(&overdue_form, "amend")?.enabled);
    assert_eq!(
        cap(&overdue_form, "amend")?.disabled_reason.as_deref(),
        Some("An OVERDUE VFR plan cannot be amended; close it with arrival location.")
    );
    Ok(())
}

#[test]
fn plan_form_caps_explain_ifr_amend_and_cancel_cutoffs() -> R {
    let policy = FaaFssPolicy::default();
    let gate = auth_gate()?;

    let draft_form =
        FlightPlanFormState::new(fixture(FlightRules::Ifr, "KORD", 120)?, gate.clone(), T0);
    assert_eq!(
        cap(&draft_form, "amend")?.disabled_reason.as_deref(),
        Some("File the draft before amending.")
    );
    assert_eq!(
        cap(&draft_form, "cancel")?.disabled_reason.as_deref(),
        Some("Only PROPOSED plans can be cancelled.")
    );

    let form_40m = FlightPlanFormState::new(
        file_ifr("KORD", 40, "IFR-KORD-40", &policy)?,
        gate.clone(),
        T0,
    );
    assert!(!cap(&form_40m, "amend")?.enabled);
    let amend_reason = cap(&form_40m, "amend")?
        .disabled_reason
        .as_deref()
        .ok_or("missing amend reason")?;
    assert!(
        amend_reason.contains("amended until 46 minutes before departure")
            && amend_reason.contains("departure is in 40 minutes")
    );
    assert!(cap(&form_40m, "cancel")?.enabled);

    let form_25m = FlightPlanFormState::new(
        file_ifr("KORD", 25, "IFR-KORD-25", &policy)?,
        gate.clone(),
        T0,
    );
    assert!(!cap(&form_25m, "cancel")?.enabled);
    let cancel_reason = cap(&form_25m, "cancel")?
        .disabled_reason
        .as_deref()
        .ok_or("missing cancel reason")?;
    assert!(
        cancel_reason.contains("cancelled until 30 minutes before departure")
            && cancel_reason.contains("departure is in 25 minutes")
    );

    let atc_locked = apply_lifecycle_action(
        &form_40m.record,
        FilingAction::MarkAtcControlled {
            activated_by_atc: false,
        },
        &policy,
        T0 + 10,
    )?;
    let locked_form = FlightPlanFormState::new(atc_locked, gate, T0 + 10);
    assert_eq!(
        cap(&locked_form, "amend")?.disabled_reason.as_deref(),
        Some("Locked by ATC.")
    );
    assert_eq!(
        cap(&locked_form, "cancel")?.disabled_reason.as_deref(),
        Some("Locked by ATC.")
    );
    Ok(())
}

#[test]
fn apply_wire_response_filed_uses_authoritative_sent_to_atc_and_coded_messages() -> R {
    let policy = FaaFssPolicy::default();
    let draft = fixture(FlightRules::Ifr, "KORD", 45)?;
    let cmd = FilingCommand::File {
        record: Box::new(draft.clone()),
    };
    let msgs = vec![
        CodedRelayMessage {
            code: Some("WARN".to_owned()),
            message: "Preferred route suggested".to_owned(),
        },
        CodedRelayMessage {
            code: None,
            message: "Plan accepted by Flight Service".to_owned(),
        },
    ];
    let filed = apply_wire_response(
        &draft,
        &cmd,
        filed_reply("IFR-RELAY-1", None, msgs),
        &policy,
        T0,
    )?;
    let FilingState::Filed(meta) = &filed.filing else {
        return Err("expected Filed".into());
    };
    assert_eq!(meta.sent_to_atc_at_unix, None);
    assert_eq!(
        meta.last_coded_messages,
        vec![
            "[WARN] Preferred route suggested",
            "Plan accepted by Flight Service"
        ]
    );

    let filed_atc = apply_wire_response(
        &draft,
        &cmd,
        filed_reply("IFR-RELAY-2", Some(T0 + 5), Vec::new()),
        &policy,
        T0,
    )?;
    let FilingState::Filed(meta2) = &filed_atc.filing else {
        return Err("expected Filed".into());
    };
    assert_eq!(meta2.sent_to_atc_at_unix, Some(T0 + 5));

    let cancel_cmd = FilingCommand::Cancel {
        record: Box::new(filed.clone()),
    };
    let cancelled = apply_wire_response(
        &filed,
        &cancel_cmd,
        WireResponse::Transitioned {
            status: FilingStatus::Cancelled,
            server_version: Some(2),
            atc_controlled: None,
            remote_plan: None,
            version_stamp: Some("20261217120500000".to_owned()),
            beacon_code: None,
            coded_messages: vec![CodedRelayMessage {
                code: Some("INFO".to_owned()),
                message: "Flight plan cancelled".to_owned(),
            }],
        },
        &policy,
        T0 + 30,
    )?;
    let FilingState::Filed(meta3) = &cancelled.filing else {
        return Err("expected Filed".into());
    };
    assert_eq!(
        meta3.last_coded_messages,
        vec!["[INFO] Flight plan cancelled"]
    );
    Ok(())
}

#[test]
fn plan_form_callsign_reg_sync() -> R {
    let gate = auth_gate()?;
    let draft = fixture(FlightRules::Ifr, "KLAX", 90)?;
    let mut form = FlightPlanFormState::new(draft, gate, T0);

    // B-04: switching to callsign without REG/ requires REG/, and clearing REG/ via SetField18Subfield
    // clears both field18.reg and aircraft_id.registration.
    form = form.reduce(
        FlightPlanFormAction::SetAircraftId {
            aircraft_id: Item7AircraftId::Callsign {
                callsign: "SOK172".to_owned(),
                registration: Some("N172SP".to_owned()),
            },
        },
        T0,
    );
    assert!(form.requires_reg_field18);
    assert!(form.encoded_field18.contains("REG/N172SP"));
    assert!(cap(&form, "file")?.enabled);

    form = form.reduce(
        FlightPlanFormAction::SetField18Subfield {
            tag: "REG/".to_owned(),
            value: String::new(),
        },
        T0,
    );
    assert!(
        form.issues
            .iter()
            .any(|i| i.code == "missing_reg_for_callsign")
    );
    assert!(!cap(&form, "file")?.enabled);

    form = form.reduce(
        FlightPlanFormAction::SetField18Subfield {
            tag: "REG/".to_owned(),
            value: "N172SP".to_owned(),
        },
        T0,
    );
    assert!(
        !form
            .issues
            .iter()
            .any(|i| i.code == "missing_reg_for_callsign")
    );
    assert!(form.encoded_field18.contains("REG/N172SP"));
    Ok(())
}

#[test]
fn plan_form_flight_type_field18_and_sar_actions() -> R {
    let gate = auth_gate()?;
    let draft = fixture(FlightRules::Ifr, "KLAX", 90)?;
    let mut form = FlightPlanFormState::new(draft, gate, T0);

    // A-05 / A-16 / G-02: flight type + out-of-order Field 18 entries emit in canonical sequence.
    form = form.reduce(
        FlightPlanFormAction::SetFlightType {
            flight_type: Some(FlightType::S),
        },
        T0,
    );
    assert_eq!(form.record.plan.flight_type, Some(FlightType::S));
    for (tag, value) in [
        ("RMK/", "DEMO CHECK"),
        ("STS/", "MEDEVAC"),
        ("OPR/", "SOKOLY AIR"),
    ] {
        form = form.reduce(
            FlightPlanFormAction::SetField18Subfield {
                tag: tag.to_owned(),
                value: value.to_owned(),
            },
            T0,
        );
    }
    assert_eq!(
        form.encoded_field18,
        "STS/MEDEVAC OPR/SOKOLY AIR RMK/DEMO CHECK"
    );

    // D-03: Item 19 survival equipment updates propagate cleanly.
    form = form.reduce(
        FlightPlanFormAction::SetEmergencyRadios {
            vhf: true,
            uhf: true,
            elba: true,
        },
        T0,
    );
    form = form.reduce(
        FlightPlanFormAction::SetSurvivalEquipment {
            polar: true,
            desert: false,
            maritime: true,
            jungle: false,
        },
        T0,
    );
    form = form.reduce(
        FlightPlanFormAction::SetLifeJackets {
            light: true,
            fluorescent: true,
            uhf: false,
            vhf: true,
        },
        T0,
    );
    form = form.reduce(
        FlightPlanFormAction::SetDinghies {
            dinghies: Some(Dinghies {
                count: 2,
                capacity: 6,
                covered: true,
                color: "ORANGE".to_owned(),
            }),
        },
        T0,
    );
    let sar = &form.record.plan.supplementary.sar;
    assert!(sar.emergency_radios.vhf && sar.emergency_radios.uhf && sar.emergency_radios.elba);
    assert!(sar.survival_equipment.polar && sar.survival_equipment.maritime);
    assert!(sar.jackets.light && sar.jackets.fluorescent && sar.jackets.vhf);
    assert_eq!(sar.dinghies.as_ref().map(|d| d.capacity), Some(6));
    Ok(())
}

#[test]
fn a_plan_is_titled_by_the_ends_it_has() -> R {
    let title = |record: &FlightPlanRecord| {
        FlightPlanListView::from_records(std::slice::from_ref(record), T0).items[0]
            .route_title
            .clone()
    };
    let mut record = fixture(FlightRules::Vfr, "KEWR", 60)?;
    record.plan.destination = Some(AerodromeLocation::parse("KABE")?);
    assert_eq!(title(&record), "KEWR → KABE");
    record.plan.destination = None;
    assert_eq!(title(&record), "From KEWR");
    record.plan.departure = None;
    assert_eq!(title(&record), "No route yet");
    Ok(())
}
