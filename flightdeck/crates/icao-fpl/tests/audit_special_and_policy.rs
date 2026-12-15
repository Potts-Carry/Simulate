//! Audit Groups B, G, and H special values, remarks isolation, and pilot/color/auth gates.

use icao_fpl::error::ValidationField;
use icao_fpl::icao::{
    AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm, Field18, FlightRules,
    Item7AircraftId, SupplementaryInfo,
};
use icao_fpl::identity::{AuthSessionGate, PilotContact, PilotProfile, UserId};
use icao_fpl::plan::{DepartureSchedule, FlightPlanRecord, PlanId};
use icao_fpl::policy::{FaaFssPolicy, FilingPolicy};
use icao_fpl::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, Field18Defaults, SurvivalAndAppearance, UserVehicle,
    VehicleId, VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};

fn base_plan_record() -> Result<FlightPlanRecord, Box<dyn std::error::Error>> {
    let uid = UserId::new("u-1")?;
    let v = UserVehicle {
        id: VehicleId::new("v-1")?,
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
            color_and_markings: "WHITE:RED".to_owned(),
            ..SurvivalAndAppearance::default()
        },
        performance: VehiclePerformance::default(),
    };
    let mut pilot = PilotProfile::new(uid.clone());
    pilot.contact = PilotContact {
        full_name: "Alex Flyer".to_owned(),
        phone: "555-1234".to_owned(),
        home_base: "N51".to_owned(),
        home_base_phone: None,
    };
    let mut rec = FlightPlanRecord::new_draft(PlanId::new("p1")?, uid, &v, &pilot, 1_700_000_000);
    rec.plan.departure = Some(AerodromeLocation::parse("N51")?);
    rec.plan.destination = Some(AerodromeLocation::parse("KDOV")?);
    rec.plan.departure_schedule =
        DepartureSchedule::from_minutes_from_now(1_700_000_000, 30, 0, "UTC");
    rec.plan.route_raw = "DCT".to_owned();
    rec.plan.total_eet = Some(DurationHm::from_hm(1, 0));
    rec.plan.supplementary.fuel_endurance = Some(DurationHm::from_hm(4, 0));
    rec.plan.supplementary.persons_on_board = "2".to_owned();
    Ok(rec)
}

#[test]
fn b01_b02_b03_b04_coordinates_zzzz_and_callsign_reg() {
    let policy = FaaFssPolicy::default();
    let now = 1_700_000_000;
    let mut rec = base_plan_record().unwrap();
    rec.plan.departure = Some(AerodromeLocation::parse("4035N07425W").unwrap());
    rec.plan.destination = Some(AerodromeLocation::parse("3907N07528W").unwrap());
    rec.plan.alternate_1 = Some(AerodromeLocation::parse("3952N07514W").unwrap());
    assert!(policy.ensure_valid(&rec.plan, now).is_ok());

    rec.plan.departure = Some(AerodromeLocation::Zzzz);
    let err = policy.validate(&rec.plan, now);
    assert!(err.iter().any(|i| i.field == ValidationField::Field18Dep));
    rec.plan.field18.dep = Some("4035N07425W".to_owned());

    rec.plan.destination = Some(AerodromeLocation::Zzzz);
    assert!(
        policy
            .validate(&rec.plan, now)
            .iter()
            .any(|i| i.field == ValidationField::Field18Dest)
    );
    rec.plan.field18.dest = Some("KDOV".to_owned());

    rec.plan.alternate_1 = Some(AerodromeLocation::Zzzz);
    assert!(
        policy
            .validate(&rec.plan, now)
            .iter()
            .any(|i| i.field == ValidationField::Field18Altn)
    );
    rec.plan.field18.altn = Some("KILG".to_owned());

    rec.plan.aircraft_type = AircraftTypeDesignator::Zzzz {
        description: String::new(),
    };
    assert!(
        policy
            .validate(&rec.plan, now)
            .iter()
            .any(|i| i.field == ValidationField::Field18Typ)
    );
    rec.plan.aircraft_type = AircraftTypeDesignator::Zzzz {
        description: "HOMEBUILT RV8".to_owned(),
    };

    rec.plan.aircraft_id = Item7AircraftId::Callsign {
        callsign: "SOK42".to_owned(),
        registration: None,
    };
    assert!(
        policy
            .validate(&rec.plan, now)
            .iter()
            .any(|i| i.field == ValidationField::Field18Reg)
    );
    rec.plan.aircraft_id = Item7AircraftId::Callsign {
        callsign: "SOK42".to_owned(),
        registration: Some("N172SP".to_owned()),
    };
    assert!(policy.ensure_valid(&rec.plan, now).is_ok());
    assert!(
        rec.plan
            .effective_field18(now)
            .format_canonical()
            .contains("REG/N172SP")
    );
    assert!(
        rec.plan
            .effective_field18(now)
            .format_canonical()
            .contains("TYP/HOMEBUILT RV8")
    );
}

#[test]
fn b05_dc_sfra_vfr_nnn_and_b06_local_time_conversion_and_dof() {
    let policy = FaaFssPolicy::default();
    let now = 1_700_000_000;
    let mut rec = base_plan_record().unwrap();
    rec.plan.flight_rules = FlightRules::Ifr;
    rec.plan.cruising_level = CruisingLevel::parse("VFR/012").unwrap();
    assert_eq!(rec.plan.cruising_level.to_icao(), "VFR/012");
    assert!(policy.ensure_valid(&rec.plan, now).is_ok());

    rec.plan.flight_rules = FlightRules::Vfr;
    assert!(
        policy
            .validate(&rec.plan, now)
            .iter()
            .any(|i| i.field == ValidationField::CruisingLevel)
    );

    // B-06: EST (-300 min) 12/15/2026 0900 -> 1400Z
    let sched = DepartureSchedule::from_local("12/15/2026", "0900", -300, "EST").unwrap();
    let (zulu_hhmm, iso) = sched.zulu_hhmm_and_iso().unwrap();
    assert_eq!(zulu_hhmm, "1400");
    assert_eq!(iso, "2026-12-15T14:00:00Z");

    // >22.5h ahead automatically generates DOF/YYMMDD.
    let mut future_rec = base_plan_record().unwrap();
    future_rec.plan.departure_schedule.departure_utc_unix = Some(now + 90_000);
    assert!(future_rec.plan.effective_field18(now).dof.is_some());
}

#[test]
fn g01_g02_remarks_isolation_and_h01_h03_h04_gates() {
    let policy = FaaFssPolicy::default();
    let now = 1_700_000_000;
    let mut rec = base_plan_record().unwrap();
    rec.plan.field18 = Field18::parse("STS/MEDEVAC OPR/SOKOLY");
    rec.plan.field18.append_rmk("ATC ROUTE REMARK");
    rec.plan.supplementary.supplemental_remarks = Some("SAR EXTRA GEAR".to_owned());
    let f18_text = rec.plan.effective_field18(now).format_canonical();
    assert_eq!(f18_text, "STS/MEDEVAC OPR/SOKOLY RMK/ATC ROUTE REMARK");
    assert!(!f18_text.contains("SAR EXTRA GEAR"));

    // H-01 missing each contact detail individually.
    let mut missing_name = rec.clone();
    missing_name.plan.pilot_data.full_name.clear();
    assert!(
        policy
            .validate(&missing_name.plan, now)
            .iter()
            .any(|i| i.field == ValidationField::PilotName)
    );

    let mut missing_phone = rec.clone();
    missing_phone.plan.pilot_data.phone.clear();
    assert!(
        policy
            .validate(&missing_phone.plan, now)
            .iter()
            .any(|i| i.field == ValidationField::PilotPhone)
    );

    let mut missing_base = rec.clone();
    missing_base.plan.pilot_data.home_base.clear();
    assert!(
        policy
            .validate(&missing_base.plan, now)
            .iter()
            .any(|i| i.field == ValidationField::PilotHomeBase)
    );

    // H-04 missing aircraft color.
    let mut missing_color = rec.clone();
    missing_color.plan.supplementary = SupplementaryInfo {
        color_and_markings: String::new(),
        sar: SurvivalAndAppearance::default(),
        ..missing_color.plan.supplementary
    };
    assert!(
        policy
            .validate(&missing_color.plan, now)
            .iter()
            .any(|i| i.field == ValidationField::AircraftColor)
    );

    // H-03 auth gate blocks signed-out & expired sessions.
    assert!(
        AuthSessionGate::SignedOut
            .require_authenticated(now)
            .is_err()
    );
    let expired = AuthSessionGate::Authenticated {
        user_id: UserId::new("u-1").unwrap(),
        expires_at_unix: Some(now - 1),
    };
    assert!(expired.require_authenticated(now).is_err());
    let valid = AuthSessionGate::Authenticated {
        user_id: UserId::new("u-1").unwrap(),
        expires_at_unix: Some(now + 3600),
    };
    assert!(valid.require_authenticated(now).is_ok());

    let _ = CruisingSpeed::Knots(115);
}
