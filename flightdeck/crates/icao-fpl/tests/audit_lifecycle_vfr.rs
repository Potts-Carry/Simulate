//! Audit Groups C (VFR lifecycle), E-01 (beacon code), and F-01..F-04 (list guards).

use icao_fpl::icao::{AerodromeLocation, DurationHm, FlightRules};
use icao_fpl::identity::{PilotContact, PilotProfile, UserId};
use icao_fpl::lifecycle::{FilingAction, FilingState, FilingStatus, apply_lifecycle_action};
use icao_fpl::plan::{DepartureSchedule, FlightPlanRecord, PlanId};
use icao_fpl::policy::FaaFssPolicy;
use icao_fpl::store::JsonDirStore;
use icao_fpl::traits::FlightPlanRepository;
use icao_fpl::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, Field18Defaults, SurvivalAndAppearance, UserVehicle,
    VehicleId, VehicleIdentity, VehiclePerformance, WakeTurbulenceCategory,
};
use icao_fpl::viewmodel::{FlightPlanListView, PlanListStatusBadge};

const T0: i64 = 1_700_000_000;

fn vfr_draft() -> Result<FlightPlanRecord, Box<dyn std::error::Error>> {
    let uid = UserId::new("pilot-vfr")?;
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
            color_and_markings: "WHITE:BLUE".to_owned(),
            ..SurvivalAndAppearance::default()
        },
        performance: VehiclePerformance::default(),
    };
    let mut pilot = PilotProfile::new(uid.clone());
    pilot.contact = PilotContact {
        full_name: "VFR Pilot".to_owned(),
        phone: "555-0199".to_owned(),
        home_base: "N51".to_owned(),
        home_base_phone: None,
    };
    let mut rec = FlightPlanRecord::new_draft(PlanId::new("vfr-1")?, uid, &v, &pilot, T0);
    rec.plan.departure = Some(AerodromeLocation::parse("N51")?);
    rec.plan.destination = Some(AerodromeLocation::parse("KMIA")?);
    rec.plan.departure_schedule = DepartureSchedule::from_minutes_from_now(T0, 15, 0, "UTC");
    rec.plan.route_raw = "DCT".to_owned();
    rec.plan.total_eet = Some(DurationHm::from_hm(2, 0));
    rec.plan.supplementary.fuel_endurance = Some(DurationHm::from_hm(5, 0));
    rec.plan.supplementary.persons_on_board = "1".to_owned();
    Ok(rec)
}

#[test]
fn c01a_to_c07a_c10a_c18_draft_file_amend_and_activate() {
    let policy = FaaFssPolicy::default();
    let mut draft = vfr_draft().unwrap();
    assert_eq!(draft.filing.remote_status(), None);
    draft.plan.flight_rules = FlightRules::Ifr;
    draft.plan.flight_rules = FlightRules::Vfr;

    let file_act = FilingAction::File {
        provider_plan_id: "FS-101".to_owned(),
        beacon_code: Some("4321".to_owned()),
    };
    let proposed = apply_lifecycle_action(&draft, file_act, &policy, T0).unwrap();
    assert_eq!(
        proposed.filing.remote_status(),
        Some(FilingStatus::Proposed)
    );
    assert!(!proposed.can_remove_from_list());

    let mut switch_rules = proposed.plan.clone();
    switch_rules.flight_rules = FlightRules::Ifr;
    assert!(
        apply_lifecycle_action(
            &proposed,
            FilingAction::Amend {
                proposed_plan: Box::new(switch_rules)
            },
            &policy,
            T0 + 60
        )
        .is_err()
    );
    assert!(
        apply_lifecycle_action(
            &proposed,
            FilingAction::Close {
                arrival_location: None
            },
            &policy,
            T0 + 60
        )
        .is_err()
    );

    let mut amended_plan = proposed.plan.clone();
    amended_plan.route_raw = "SBJ V3".to_owned();
    let amended = apply_lifecycle_action(
        &proposed,
        FilingAction::Amend {
            proposed_plan: Box::new(amended_plan),
        },
        &policy,
        T0 + 120,
    )
    .unwrap();
    assert_eq!(amended.filing.remote_status(), Some(FilingStatus::Proposed));

    let active = apply_lifecycle_action(
        &amended,
        FilingAction::Activate {
            departure_utc_unix: T0 + 1800,
        },
        &policy,
        T0 + 180,
    )
    .unwrap();
    assert_eq!(active.filing.remote_status(), Some(FilingStatus::Active));
    assert!(
        apply_lifecycle_action(
            &active,
            FilingAction::Activate {
                departure_utc_unix: T0 + 1800
            },
            &policy,
            T0 + 200
        )
        .is_err()
    );
}

#[test]
fn c08a_c09a_c11a_c16a_e01_active_amend_and_close() {
    let policy = FaaFssPolicy::default();
    let proposed = apply_lifecycle_action(
        &vfr_draft().unwrap(),
        FilingAction::File {
            provider_plan_id: "FS-101".to_owned(),
            beacon_code: Some("4321".to_owned()),
        },
        &policy,
        T0,
    )
    .unwrap();
    let active = apply_lifecycle_action(
        &proposed,
        FilingAction::Activate {
            departure_utc_unix: T0,
        },
        &policy,
        T0,
    )
    .unwrap();
    assert!(apply_lifecycle_action(&active, FilingAction::Cancel, &policy, T0 + 60).is_err());

    let mut active_route = active.plan.clone();
    active_route.route_raw = "SBJ V3 MXE".to_owned();
    let active_amended = apply_lifecycle_action(
        &active,
        FilingAction::Amend {
            proposed_plan: Box::new(active_route),
        },
        &policy,
        T0 + 120,
    )
    .unwrap();
    assert_eq!(
        active_amended.filing.remote_status(),
        Some(FilingStatus::Active)
    );

    let closed = apply_lifecycle_action(
        &active_amended,
        FilingAction::Close {
            arrival_location: None,
        },
        &policy,
        T0 + 600,
    )
    .unwrap();
    assert_eq!(closed.filing.remote_status(), Some(FilingStatus::Closed));
    assert!(closed.can_remove_from_list());
    assert!(apply_lifecycle_action(&closed, FilingAction::Cancel, &policy, T0 + 700).is_err());
    if let FilingState::Filed(meta) = &closed.filing {
        assert_eq!(meta.beacon_code.as_deref(), Some("4321"));
        assert!(!meta.sar_active);
    }
}

#[test]
fn c12a_c17a_auto_cancel_after_2h_and_immutable() {
    let policy = FaaFssPolicy::default();
    let proposed = apply_lifecycle_action(
        &vfr_draft().unwrap(),
        FilingAction::File {
            provider_plan_id: "FS-102".to_owned(),
            beacon_code: Some("1202".to_owned()),
        },
        &policy,
        T0,
    )
    .unwrap();
    let auto_cancelled = apply_lifecycle_action(
        &proposed,
        FilingAction::ApplyClockTick,
        &policy,
        T0 + 900 + 2 * 3600,
    )
    .unwrap();
    assert_eq!(
        auto_cancelled.filing.remote_status(),
        Some(FilingStatus::Cancelled)
    );
    assert!(auto_cancelled.can_remove_from_list());
    assert!(
        apply_lifecycle_action(
            &auto_cancelled,
            FilingAction::Activate {
                departure_utc_unix: T0
            },
            &policy,
            T0 + 9000
        )
        .is_err()
    );
}

fn make_overdue_plan(
    policy: &FaaFssPolicy,
) -> Result<
    (
        icao_fpl::FlightPlanRecord,
        icao_fpl::FlightPlanRecord,
        icao_fpl::FlightPlanRecord,
    ),
    Box<dyn std::error::Error>,
> {
    let draft = vfr_draft()?;
    let proposed = apply_lifecycle_action(
        &draft,
        FilingAction::File {
            provider_plan_id: "FS-103".to_owned(),
            beacon_code: Some("1203".to_owned()),
        },
        policy,
        T0,
    )?;
    let active = apply_lifecycle_action(
        &proposed,
        FilingAction::Activate {
            departure_utc_unix: T0,
        },
        policy,
        T0,
    )?;
    let overdue = apply_lifecycle_action(
        &active,
        FilingAction::ApplyClockTick,
        policy,
        T0 + 7200 + 1800,
    )?;
    Ok((proposed, active, overdue))
}

#[test]
fn c13a_c14a_c15a_f01_to_f04_overdue_and_list_guards() {
    let policy = FaaFssPolicy::default();
    let (proposed, active, overdue) = make_overdue_plan(&policy).unwrap();
    assert_eq!(overdue.filing.remote_status(), Some(FilingStatus::Overdue));
    assert!(!overdue.can_remove_from_list());

    let list_view = FlightPlanListView::from_records(&[proposed, active, overdue.clone()], T0);
    assert_eq!(
        list_view.items[0].status_badge,
        PlanListStatusBadge::Overdue
    );
    assert!(list_view.items[0].requires_arrival_location_on_close);
    assert!(!list_view.items[0].can_remove);

    let dir = std::env::temp_dir().join(format!("icao-fpl-f03-{T0}"));
    drop(std::fs::remove_dir_all(&dir));
    let store = JsonDirStore::new(&dir);
    store.upsert_plan(overdue.clone()).unwrap();
    assert!(
        store
            .remove_plan_guarded(&overdue.owner_user_id, &overdue.id)
            .is_err()
    );
    assert!(
        apply_lifecycle_action(
            &overdue,
            FilingAction::Close {
                arrival_location: Some("   ".to_owned())
            },
            &policy,
            T0 + 9500
        )
        .is_err()
    );

    let closed_late = apply_lifecycle_action(
        &overdue,
        FilingAction::Close {
            arrival_location: Some("Landed at KMIA".to_owned()),
        },
        &policy,
        T0 + 9600,
    )
    .unwrap();
    assert_eq!(
        closed_late.filing.remote_status(),
        Some(FilingStatus::Closed)
    );
    store.upsert_plan(closed_late.clone()).unwrap();
    assert!(
        store
            .remove_plan_guarded(&closed_late.owner_user_id, &closed_late.id)
            .unwrap()
    );
    drop(std::fs::remove_dir_all(&dir));
}
