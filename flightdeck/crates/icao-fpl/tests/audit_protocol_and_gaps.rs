//! Verification tests for newly closed audit validation and policy gaps.

use icao_fpl::error::ValidationField;
use icao_fpl::icao::{
    AerodromeLocation, DurationHm, Field18, FlightRules, RouteField, SupplementaryInfo,
};
use icao_fpl::identity::{AuthSessionGate, PilotContact, PilotProfile, UserId};
use icao_fpl::lifecycle::{ArtccCutoffGroup, FilingAction, apply_lifecycle_action};
use icao_fpl::plan::{DepartureSchedule, FlightPlanRecord, PlanId};
use icao_fpl::policy::{FaaFssPolicy, FilingPolicy};
use icao_fpl::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, Field18Defaults, SurvivalAndAppearance, UserVehicle,
    VehicleId, VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};
use icao_fpl::viewmodel::{FlightPlanFormAction, FlightPlanFormState};

const T0: i64 = 1_700_000_000;

fn make_fixture()
-> Result<(UserId, UserVehicle, PilotProfile, FlightPlanRecord), Box<dyn std::error::Error>> {
    let uid = UserId::new("u-gap")?;
    let vehicle = UserVehicle {
        id: VehicleId::new("v-gap")?,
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
        full_name: "Test Pilot".to_owned(),
        phone: "555-1000".to_owned(),
        home_base: "N51".to_owned(),
        home_base_phone: None,
    };
    let mut rec =
        FlightPlanRecord::new_draft(PlanId::new("gap-1")?, uid.clone(), &vehicle, &pilot, T0);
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
fn a14_route_speed_level_with_slash_and_optional_n() {
    let route = RouteField::parse("MSN/N0150VFR/075 4035N/07425W/N0150A095 SBJ/0140A065").unwrap();
    assert_eq!(
        route.to_icao(),
        "MSN/N0150VFR/075 4035N/07425W/N0150A095 SBJ/N0140A065"
    );
    assert_eq!(route.for_navlog_or_briefing(), "MSN 4035N/07425W SBJ");
    assert!(RouteField::parse("MSN/N0150").is_err());
    assert!(RouteField::parse("MSN/A095").is_err());
}

#[test]
fn a16_field18_deep_validation() {
    let mut ok_f18 = Field18::parse(
        "DOF/261215 EET/SBJ0020 ORGN/KSOKOLYA DLE/ARD0015 RALT/KDOV KILG TALT/KABE RIF/MXE V3 KDOV",
    );
    assert!(ok_f18.validate(Some(DurationHm::from_hm(1, 0))).is_empty());

    ok_f18.dof = Some("261399".to_owned());
    assert!(!ok_f18.validate(None).is_empty());
    ok_f18.dof = Some("261215".to_owned());

    ok_f18.orgn = Some("SHORT".to_owned());
    assert!(!ok_f18.validate(None).is_empty());
    ok_f18.orgn = Some("KSOKOLYA".to_owned());

    ok_f18.talt = Some("KABE KDOV".to_owned());
    assert!(!ok_f18.validate(None).is_empty());
    ok_f18.talt = Some("KABE".to_owned());

    ok_f18.rmk = Some("BAD;PUNCTUATION".to_owned());
    assert!(
        ok_f18
            .validate(None)
            .iter()
            .any(|i| i.code == "invalid_field18_charset")
    );
}

#[test]
fn item_18_findings_name_the_entry_they_are_about() {
    let fields = |text: &str| -> Vec<ValidationField> {
        Field18::parse(text)
            .validate(Some(DurationHm::from_hm(1, 0)))
            .into_iter()
            .map(|issue| issue.field)
            .collect()
    };
    for (text, field) in [
        ("PBN/Z9", ValidationField::Field18Pbn),
        ("DOF/2612", ValidationField::Field18Dof),
        ("EET/SBJ0130", ValidationField::Field18Eet),
        ("CODE/XYZ", ValidationField::Field18Code),
        ("DLE/ARD", ValidationField::Field18Dle),
        ("ORGN/SHORT", ValidationField::Field18Orgn),
        ("PER/Z", ValidationField::Field18Per),
        ("RALT/K", ValidationField::Field18Ralt),
        ("TALT/KABE KDOV", ValidationField::Field18Talt),
        ("RIF/MSN/N0150", ValidationField::Field18Rif),
        ("NAV/GBAS;SBAS", ValidationField::Field18Nav),
        ("STS/HOSP RMK/FUEL-STOP", ValidationField::Field18Rmk),
    ] {
        assert_eq!(fields(text), [field], "{text}");
    }
    assert_eq!(
        fields("ORGN/KSOKOLY;"),
        [ValidationField::Field18Orgn],
        "one finding per entry"
    );
    let long = format!("RMK/{}", "A".repeat(330));
    assert_eq!(fields(&long), [ValidationField::Field18]);
}

#[test]
fn a16_field18_form_actions_cover_all_subfields() {
    let (uid, _v, _p, rec) = make_fixture().unwrap();
    let gate = AuthSessionGate::Authenticated {
        user_id: uid,
        expires_at_unix: Some(T0 + 3600),
    };
    let form = FlightPlanFormState::new(rec, gate, T0)
        .reduce(
            FlightPlanFormAction::SetField18Subfield {
                tag: "EET/".to_owned(),
                value: "SBJ0020".to_owned(),
            },
            T0,
        )
        .reduce(
            FlightPlanFormAction::SetField18Subfield {
                tag: "SEL/".to_owned(),
                value: "ABCD".to_owned(),
            },
            T0,
        )
        .reduce(
            FlightPlanFormAction::SetField18Subfield {
                tag: "DLE/".to_owned(),
                value: "ARD0015".to_owned(),
            },
            T0,
        )
        .reduce(
            FlightPlanFormAction::SetField18Subfield {
                tag: "RALT/".to_owned(),
                value: "KILG".to_owned(),
            },
            T0,
        )
        .reduce(
            FlightPlanFormAction::SetField18Subfield {
                tag: "TALT/".to_owned(),
                value: "KABE".to_owned(),
            },
            T0,
        )
        .reduce(
            FlightPlanFormAction::SetField18Subfield {
                tag: "RIF/".to_owned(),
                value: "MXE V3 KDOV".to_owned(),
            },
            T0,
        );
    assert!(form.encoded_field18.contains("EET/SBJ0020"));
    assert!(form.encoded_field18.contains("SEL/ABCD"));
    assert!(form.encoded_field18.contains("DLE/ARD0015"));
    assert!(form.encoded_field18.contains("RALT/KILG"));
    assert!(form.encoded_field18.contains("TALT/KABE"));
    assert!(form.encoded_field18.contains("RIF/MXE V3 KDOV"));
}

#[test]
fn d03_h04_item19_charset_checks() {
    let supp = SupplementaryInfo {
        fuel_endurance: Some(DurationHm::from_hm(3, 0)),
        persons_on_board: "1".to_owned(),
        color_and_markings: "WHITE;RED".to_owned(),
        supplemental_remarks: Some("BAD!".to_owned()),
        pilot_in_command: Some("PILOT/BAD".to_owned()),
        sar: SurvivalAndAppearance::default(),
    };
    let issues = supp.validate(true);
    assert!(
        issues
            .iter()
            .any(|i| i.field == ValidationField::AircraftColor)
    );
    assert!(
        issues
            .iter()
            .any(|i| i.field == ValidationField::SupplementalRemarks)
    );
    assert!(issues.iter().any(|i| i.field == ValidationField::PilotData));
}

#[test]
fn extended_form_actions_set_sar_eta_and_artcc() {
    let (uid, _v, _p, rec) = make_fixture().unwrap();
    let gate = AuthSessionGate::Authenticated {
        user_id: uid,
        expires_at_unix: Some(T0 + 3600),
    };
    let form = FlightPlanFormState::new(rec, gate, T0)
        .reduce(
            FlightPlanFormAction::SetTotalEet {
                hhmm: "0000".to_owned(),
            },
            T0,
        )
        .reduce(
            FlightPlanFormAction::SetEta {
                eta_utc_unix: Some(T0 + 5400),
            },
            T0,
        )
        .reduce(
            FlightPlanFormAction::SetEmergencyRadios {
                vhf: true,
                uhf: false,
                elba: true,
            },
            T0,
        )
        .reduce(
            FlightPlanFormAction::SetSurvivalEquipment {
                polar: false,
                desert: false,
                maritime: true,
                jungle: false,
            },
            T0,
        )
        .reduce(
            FlightPlanFormAction::SetLifeJackets {
                light: true,
                fluorescent: true,
                uhf: false,
                vhf: true,
            },
            T0,
        )
        .reduce(
            FlightPlanFormAction::SetArtccGroup {
                group: Some(ArtccCutoffGroup::Boston),
            },
            T0,
        );
    assert!(form.issues.is_empty());
    assert!(form.record.plan.supplementary.sar.emergency_radios.elba);
    assert!(
        form.record
            .plan
            .supplementary
            .sar
            .survival_equipment
            .maritime
    );
    assert!(form.record.plan.supplementary.sar.jackets.fluorescent);
    assert_eq!(
        form.record.plan.artcc_cutoff_override,
        Some(ArtccCutoffGroup::Boston)
    );
}

#[test]
fn faa_policy_dc_frz_blocks_locations_routes_and_geometry() {
    let policy = FaaFssPolicy::default();
    let (_uid, _v, _p, mut rec) = make_fixture().unwrap();

    rec.plan.alternate_1 = Some(AerodromeLocation::parse("KDCA").unwrap());
    assert!(
        policy
            .validate(&rec.plan, T0)
            .iter()
            .any(|i| i.code == "dc_frz_restricted")
    );
    rec.plan.alternate_1 = None;
    rec.plan.route_raw = "SBJ KDCA DCT".to_owned();
    assert!(
        policy
            .validate(&rec.plan, T0)
            .iter()
            .any(|i| i.code == "dc_frz_restricted")
    );
    rec.plan.route_raw = "DCT".to_owned();

    let geo_policy = FaaFssPolicy {
        enforce_dc_frz_block: true,
        route_intersects_dc_frz: true,
    };
    assert!(
        geo_policy
            .validate(&rec.plan, T0)
            .iter()
            .any(|i| i.code == "dc_frz_restricted")
    );
}

#[test]
fn artcc_cutoff_override_and_vfr_activation_window() {
    let policy = FaaFssPolicy::default();
    let (_uid, _v, _p, mut rec) = make_fixture().unwrap();

    // Custom airport using explicit ZBW (Boston 75-min cutoff) override.
    rec.plan.departure = Some(AerodromeLocation::parse("KXYZ").unwrap());
    rec.plan.flight_rules = FlightRules::Ifr;
    rec.plan.artcc_cutoff_override = Some(ArtccCutoffGroup::from_artcc_id("ZBW"));
    rec.plan.departure_schedule = DepartureSchedule::from_minutes_from_now(T0, 65, 0, "UTC");
    let filed_ifr = apply_lifecycle_action(
        &rec,
        FilingAction::File {
            provider_plan_id: "ZBW-1".to_owned(),
            beacon_code: None,
        },
        &policy,
        T0,
    )
    .unwrap();
    let mut updated = filed_ifr.plan.clone();
    updated.route_raw = "MXE DCT".to_owned();
    assert!(
        apply_lifecycle_action(
            &filed_ifr,
            FilingAction::Amend {
                proposed_plan: Box::new(updated)
            },
            &policy,
            T0
        )
        .is_err()
    );

    // VFR C-05A past activation cutoff (-30 min allowed, -31 min refused).
    let (_uid2, _v2, _p2, rec_vfr) = make_fixture().unwrap();
    let proposed = apply_lifecycle_action(
        &rec_vfr,
        FilingAction::File {
            provider_plan_id: "VFR-1".to_owned(),
            beacon_code: Some("1201".to_owned()),
        },
        &policy,
        T0,
    )
    .unwrap();
    assert!(
        apply_lifecycle_action(
            &proposed,
            FilingAction::Activate {
                departure_utc_unix: T0 - 1801
            },
            &policy,
            T0
        )
        .is_err()
    );
    assert!(
        apply_lifecycle_action(
            &proposed,
            FilingAction::Activate {
                departure_utc_unix: T0 - 1800
            },
            &policy,
            T0
        )
        .is_ok()
    );
}
