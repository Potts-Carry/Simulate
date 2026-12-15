//! Audit Group C IFR filing lifecycle, ARTCC cutoffs, and ATC lock tests.

use icao_fpl::icao::{AerodromeLocation, CruisingLevel, DurationHm, FlightRules};
use icao_fpl::identity::{PilotContact, PilotProfile, UserId};
use icao_fpl::lifecycle::{FilingAction, FilingState, FilingStatus, apply_lifecycle_action};
use icao_fpl::plan::{DepartureSchedule, FlightPlanRecord, PlanId};
use icao_fpl::policy::FaaFssPolicy;
use icao_fpl::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, Field18Defaults, SurvivalAndAppearance, UserVehicle,
    VehicleId, VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};

const T0: i64 = 1_700_000_000;

fn ifr_draft(
    dep_airport: &str,
    lead_minutes: i64,
) -> Result<FlightPlanRecord, Box<dyn std::error::Error>> {
    let uid = UserId::new("pilot-ifr")?;
    let mut v = UserVehicle {
        id: VehicleId::new("v-ifr")?,
        owner_user_id: uid.clone(),
        display_name: "SR22".to_owned(),
        is_default: true,
        identity: VehicleIdentity {
            registration: "N22SR".to_owned(),
            default_callsign: None,
            aircraft_type: AircraftTypeDesignator::Icao("SR22".to_owned()),
            wake_turbulence: WakeTurbulenceCategory::Light,
            icao24_hex: None,
            home_base: None,
        },
        avionics: AvionicsEquipment::default(),
        field18_defaults: Field18Defaults::default(),
        sar: SurvivalAndAppearance {
            color_and_markings: "WHITE:BLACK".to_owned(),
            ..SurvivalAndAppearance::default()
        },
        performance: VehiclePerformance::default(),
    };
    v.performance.default_flight_rules = FlightRules::Ifr;
    v.performance.default_level = CruisingLevel::AltitudeHundredsFt(90);

    let mut pilot = PilotProfile::new(uid.clone());
    pilot.contact = PilotContact {
        full_name: "IFR Pilot".to_owned(),
        phone: "555-0200".to_owned(),
        home_base: dep_airport.to_owned(),
        home_base_phone: None,
    };
    let mut rec = FlightPlanRecord::new_draft(PlanId::new("ifr-1")?, uid, &v, &pilot, T0);
    rec.plan.departure = Some(AerodromeLocation::parse(dep_airport)?);
    rec.plan.destination = Some(AerodromeLocation::parse("KATL")?);
    rec.plan.departure_schedule = DepartureSchedule {
        departure_utc_unix: Some(T0 + lead_minutes * 60),
        tz_offset_minutes: 0,
        tz_label: "UTC".to_owned(),
    };
    rec.plan.route_raw = "SBJ J80".to_owned();
    rec.plan.total_eet = Some(DurationHm::from_hm(2, 15));
    rec.plan.supplementary.fuel_endurance = Some(DurationHm::from_hm(5, 0));
    rec.plan.supplementary.persons_on_board = "2".to_owned();
    Ok(rec)
}

#[test]
fn c04b_c06b_artcc_cutoff_matrix_across_all_5_groups() {
    let policy = FaaFssPolicy::default();
    let cases = [
        ("PANC", 30, 60),   // Anchorage: 30m blocked, 60m ok
        ("KBOS", 30, 75),   // Boston: 30m blocked, 75m ok
        ("KIND", 30, 80),   // Indianapolis: 30m blocked, 80m ok
        ("KJFK", 30, 80),   // New York: 30m blocked, 80m ok
        ("PHNL", 30, 1440), // Honolulu: 30m blocked, 24h ok
        ("PGUM", 30, 1440), // Guam: 30m blocked, 24h ok
        ("KORD", 30, 65),   // Standard: 30m blocked (amend<46m & cancel<=30m), 65m ok
    ];

    for (airport, blocked_min, safe_min) in cases {
        let blocked_draft = ifr_draft(airport, blocked_min).unwrap();
        let blocked_filed = apply_lifecycle_action(
            &blocked_draft,
            FilingAction::File {
                provider_plan_id: format!("IFR-BLK-{airport}"),
                beacon_code: None,
            },
            &policy,
            T0,
        )
        .unwrap();

        let mut alt_plan = blocked_filed.plan.clone();
        alt_plan.cruising_level = CruisingLevel::AltitudeHundredsFt(110);
        assert!(
            apply_lifecycle_action(
                &blocked_filed,
                FilingAction::Amend {
                    proposed_plan: Box::new(alt_plan),
                },
                &policy,
                T0,
            )
            .is_err(),
            "{airport} amend at {blocked_min}m should be refused"
        );
        assert!(
            apply_lifecycle_action(&blocked_filed, FilingAction::Cancel, &policy, T0).is_err(),
            "{airport} cancel at {blocked_min}m should be refused"
        );

        let safe_draft = ifr_draft(airport, safe_min).unwrap();
        let safe_filed = apply_lifecycle_action(
            &safe_draft,
            FilingAction::File {
                provider_plan_id: format!("IFR-OK-{airport}"),
                beacon_code: None,
            },
            &policy,
            T0,
        )
        .unwrap();
        let mut safe_alt = safe_filed.plan.clone();
        safe_alt.cruising_level = CruisingLevel::AltitudeHundredsFt(110);
        let amended = apply_lifecycle_action(
            &safe_filed,
            FilingAction::Amend {
                proposed_plan: Box::new(safe_alt),
            },
            &policy,
            T0,
        )
        .unwrap();
        assert_eq!(amended.filing.remote_status(), Some(FilingStatus::Proposed));

        let cancelled =
            apply_lifecycle_action(&amended, FilingAction::Cancel, &policy, T0).unwrap();
        assert_eq!(
            cancelled.filing.remote_status(),
            Some(FilingStatus::Cancelled)
        );
    }
}

#[test]
fn c08b_c09b_c10b_c18_ifr_rules() {
    let policy = FaaFssPolicy::default();
    let filed = apply_lifecycle_action(
        &ifr_draft("KORD", 120).unwrap(), // < 3 hours
        FilingAction::File {
            provider_plan_id: "IFR-LATE".to_owned(),
            beacon_code: None,
        },
        &policy,
        T0,
    )
    .unwrap();
    if let FilingState::Filed(meta) = &filed.filing {
        assert_eq!(meta.sent_to_atc_at_unix, Some(T0)); // C-08B immediate transmit
    } else {
        panic!("expected Filed");
    }

    assert!(
        apply_lifecycle_action(
            &filed,
            FilingAction::Activate {
                departure_utc_unix: T0
            },
            &policy,
            T0
        )
        .is_err()
    );
    assert!(
        apply_lifecycle_action(
            &filed,
            FilingAction::Close {
                arrival_location: None
            },
            &policy,
            T0
        )
        .is_err()
    );

    let mut to_vfr = filed.plan.clone();
    to_vfr.flight_rules = FlightRules::Vfr;
    assert!(
        apply_lifecycle_action(
            &filed,
            FilingAction::Amend {
                proposed_plan: Box::new(to_vfr)
            },
            &policy,
            T0,
        )
        .is_err()
    );
}

#[test]
fn c11b_atc_takeover_locks_ifr() {
    let policy = FaaFssPolicy::default();
    let filed = apply_lifecycle_action(
        &ifr_draft("KORD", 120).unwrap(),
        FilingAction::File {
            provider_plan_id: "IFR-LATE".to_owned(),
            beacon_code: None,
        },
        &policy,
        T0,
    )
    .unwrap();
    let atc_taken = apply_lifecycle_action(
        &filed,
        FilingAction::MarkAtcControlled {
            activated_by_atc: true,
        },
        &policy,
        T0 + 300,
    )
    .unwrap();
    assert_eq!(atc_taken.filing.remote_status(), Some(FilingStatus::Active));
    assert!(
        apply_lifecycle_action(
            &atc_taken,
            FilingAction::Amend {
                proposed_plan: Box::new(atc_taken.plan.clone())
            },
            &policy,
            T0 + 360,
        )
        .is_err()
    );
    assert!(apply_lifecycle_action(&atc_taken, FilingAction::Cancel, &policy, T0 + 360).is_err());
    assert!(
        apply_lifecycle_action(
            &atc_taken,
            FilingAction::Close {
                arrival_location: None
            },
            &policy,
            T0 + 360
        )
        .is_err()
    );
}
