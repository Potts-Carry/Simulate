//! Audit Group A (A-01 through A-16) form coverage and field syntax tests.

use icao_fpl::briefing_payload::build_route_briefing_payload;
use icao_fpl::error::ValidationField;
use icao_fpl::icao::{
    AerodromeLocation, CruisingLevel, CruisingSpeed, Field18, FlightRules, FlightType, RouteField,
    RouteToken,
};
use icao_fpl::identity::{PilotContact, PilotProfile, UserId};
use icao_fpl::plan::{FlightPlanRecord, PlanId};
use icao_fpl::vehicle::{
    Adsb1090Code, AdsbUatCode, AircraftTypeDesignator, AvionicsEquipment, ComNavCode,
    ComNavEquipment, EquipmentToggle, Field18Defaults, SurveillanceEquipment,
    SurvivalAndAppearance, TransponderCode, UserVehicle, VehicleId, VehicleIdentity,
    VehiclePerformance, WakeTurbulenceCategory,
};

fn test_vehicle() -> Result<UserVehicle, String> {
    Ok(UserVehicle {
        id: VehicleId::new("v-1")?,
        owner_user_id: UserId::new("u-1")?,
        display_name: "Skyhawk".to_owned(),
        is_default: true,
        identity: VehicleIdentity {
            registration: "N172SP".to_owned(),
            default_callsign: None,
            aircraft_type: AircraftTypeDesignator::Icao("C172".to_owned()),
            wake_turbulence: WakeTurbulenceCategory::Light,
            icao24_hex: Some("A1B2C3".to_owned()),
            home_base: Some("KDOV".to_owned()),
        },
        avionics: AvionicsEquipment::default(),
        field18_defaults: Field18Defaults::default(),
        sar: SurvivalAndAppearance {
            color_and_markings: "WHITE:BLUE".to_owned(),
            ..SurvivalAndAppearance::default()
        },
        performance: VehiclePerformance::default(),
    })
}

#[test]
fn a02_all_37_field_10a_codes_and_ordering() {
    assert_eq!(ComNavCode::ALL.len(), 37);
    let mut entries = Vec::new();
    for code in ComNavCode::ALL {
        if code != ComNavCode::N {
            entries.push(EquipmentToggle::serviceable(code));
        }
    }
    entries.reverse();
    let eq = ComNavEquipment { entries };
    assert!(eq.validate().is_empty());
    let encoded = eq.encode(&Field18::default());
    assert!(encoded.starts_with('S'));
    assert!(encoded.ends_with('Z'));
    assert!(!encoded.contains('N'));

    let conflict = ComNavEquipment {
        entries: vec![
            EquipmentToggle::serviceable(ComNavCode::N),
            EquipmentToggle::serviceable(ComNavCode::G),
        ],
    };
    assert!(!conflict.validate().is_empty());

    let f18 = Field18 {
        pbn: vec!["B2".to_owned()],
        nav: Some("SBAS".to_owned()),
        ..Field18::default()
    };
    let min_eq = ComNavEquipment {
        entries: vec![EquipmentToggle::serviceable(ComNavCode::S)],
    };
    assert_eq!(min_eq.encode(&f18), "SRZ");
}

#[test]
fn a03_surveillance_10b_rules_mel_and_7_cases() {
    assert_eq!(SurveillanceEquipment::nil().encode(), "N");
    assert!(SurveillanceEquipment::parse_strict("NA").is_err());
    assert!(SurveillanceEquipment::parse_strict("AC").is_err());
    assert!(SurveillanceEquipment::parse_strict("SB1B2").is_err());
    assert!(SurveillanceEquipment::parse_strict("CU1U2").is_err());
    assert!(SurveillanceEquipment::parse_strict("EV1V2").is_err());

    let mode_ac = SurveillanceEquipment {
        transponder: Some(EquipmentToggle::serviceable(TransponderCode::C)),
        ..SurveillanceEquipment::nil()
    };
    assert_eq!(mode_ac.encode(), "C");

    let mode_s_b1 = SurveillanceEquipment {
        transponder: Some(EquipmentToggle::serviceable(TransponderCode::S)),
        adsb_1090: Some(EquipmentToggle::serviceable(Adsb1090Code::B1)),
        ..SurveillanceEquipment::nil()
    };
    assert_eq!(mode_s_b1.encode(), "SB1");

    let mut uat_mel = SurveillanceEquipment {
        transponder: Some(EquipmentToggle::serviceable(TransponderCode::C)),
        adsb_uat: Some(EquipmentToggle::inoperative(AdsbUatCode::U1)),
        ..SurveillanceEquipment::nil()
    };
    assert_eq!(uat_mel.encode(), "C");
    uat_mel.adsb_uat = Some(EquipmentToggle::serviceable(AdsbUatCode::U1));
    assert_eq!(uat_mel.encode(), "CU1");

    let mode_s_fans = SurveillanceEquipment {
        transponder: Some(EquipmentToggle::serviceable(TransponderCode::S)),
        adsc_fans_d1: Some(true),
        ..SurveillanceEquipment::nil()
    };
    assert_eq!(mode_s_fans.encode(), "SD1");

    let mode_s_b1_d1 = SurveillanceEquipment {
        transponder: Some(EquipmentToggle::serviceable(TransponderCode::S)),
        adsb_1090: Some(EquipmentToggle::serviceable(Adsb1090Code::B1)),
        adsc_fans_d1: Some(true),
        ..SurveillanceEquipment::nil()
    };
    assert_eq!(mode_s_b1_d1.encode(), "SB1D1");

    let parsed = SurveillanceEquipment::parse_strict("LHX").unwrap_err();
    assert!(!parsed.is_empty());
}

#[test]
fn a04_a05_a06_a07_a08_rules_types_wake_speed_level() {
    assert_eq!(FlightRules::parse("VFR"), Some(FlightRules::Vfr));
    assert_eq!(FlightRules::parse("IFR"), Some(FlightRules::Ifr));
    assert_eq!(FlightType::ALL.len(), 6);
    assert_eq!(WakeTurbulenceCategory::ALL.len(), 3);

    let s1 = CruisingSpeed::parse("N0085").unwrap();
    assert_eq!(s1.to_icao(), "N0085");
    let m1 = CruisingSpeed::parse("M084").unwrap();
    assert_eq!(m1.to_icao(), "M084");
    assert_eq!(m1.to_icao().len(), 4);
    assert!(CruisingSpeed::parse("N0000").is_err());
    assert!(CruisingSpeed::parse("M0084").is_err());

    for raw in ["F190", "S1230", "A090", "M0230", "VFR", "VFR/012"] {
        let lvl = CruisingLevel::parse(raw).unwrap();
        assert_eq!(lvl.to_icao(), raw);
    }
}

#[test]
fn a09_a10_a11_a12_a13_a14_route_tokens_and_navlog_exclusion() {
    for form in [
        "0000/0000",
        "9000N/18000W",
        "4059S/07459E",
        "4030N07415W",
        "4030N/07415W",
    ] {
        let tok = RouteToken::parse(form).unwrap();
        assert!(matches!(tok, RouteToken::LatLonDegMin { .. }));
    }
    let omitted_hemi = RouteToken::parse("4030/07415").unwrap();
    assert_eq!(omitted_hemi.to_icao(), "4030N/07415W");

    for opt_min in ["40N074W", "4030S074E", "40N07415E", "4030N07415W"] {
        let tok = RouteToken::parse(opt_min).unwrap();
        assert_eq!(tok.to_icao(), opt_min);
    }

    for frd in ["SB001001", "SBJ360999", "CUTOP090045"] {
        let tok = RouteToken::parse(frd).unwrap();
        assert_eq!(tok.to_icao(), frd);
    }

    let route = RouteField::parse(
        "PORTT4 SBJ V3 J80 MXE4/N0150A095 4030N/07415W/M084M0230 40N074W/N0200F240 STAR2",
    )
    .unwrap();
    let navlog = route.for_navlog_or_briefing();
    assert!(!navlog.contains("N0150A095"));
    assert!(!navlog.contains("M084M0230"));
    assert!(!navlog.contains("N0200F240"));
    assert!(navlog.contains("MXE4"));
    assert!(navlog.contains("4030N/07415W"));
    assert!(navlog.contains("40N074W"));

    assert!(RouteField::parse("MSN/N0150").is_err());

    let v = test_vehicle().unwrap();
    let mut pilot = PilotProfile::new(UserId::new("u-1").unwrap());
    pilot.contact = PilotContact {
        full_name: "Jane Pilot".to_owned(),
        phone: "555-0100".to_owned(),
        home_base: "KDOV".to_owned(),
        home_base_phone: None,
    };
    let mut draft = FlightPlanRecord::new_draft(
        PlanId::new("p-1").unwrap(),
        UserId::new("u-1").unwrap(),
        &v,
        &pilot,
        1_700_000_000,
    );
    // A-15: no silent departure/destination/route/EET defaults.
    assert!(draft.plan.departure.is_none());
    assert!(draft.plan.destination.is_none());
    assert!(draft.plan.route_raw.is_empty());
    assert!(draft.plan.total_eet.is_none());

    draft.plan.departure = Some(AerodromeLocation::parse("KDOV").unwrap());
    draft.plan.destination = Some(AerodromeLocation::parse("KBOS").unwrap());
    draft.plan.route_raw = "SBJ V3 MSN/N0150A095".to_owned();
    let payload =
        build_route_briefing_payload(&draft.plan, 25, false, "", true, 1_700_000_000).unwrap();
    assert_eq!(payload["route"], "SBJ V3 MSN");

    draft.plan.route_raw = String::new();
    let direct =
        build_route_briefing_payload(&draft.plan, 25, false, "", true, 1_700_000_000).unwrap();
    assert_eq!(direct["route"], "DCT");

    // A briefing for another route than the one written would be worse than none.
    draft.plan.route_raw = "SBJ V3 SOMEWHERE!".to_owned();
    let refused =
        build_route_briefing_payload(&draft.plan, 25, false, "", true, 1_700_000_000).unwrap_err();
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].field, ValidationField::Route);
    assert!(refused[0].message.contains("SOMEWHERE!"));
}

#[test]
fn a16_field18_canonical_order_and_empty_zero() {
    assert_eq!(Field18::default().format_canonical(), "0");
    let parsed = Field18::parse("RMK/TEST ALTN/KPHL STS/HOSP PBN/B2 CODE/A1B2C3");
    let canonical = parsed.format_canonical();
    assert_eq!(canonical, "STS/HOSP PBN/B2 CODE/A1B2C3 ALTN/KPHL RMK/TEST");
}
