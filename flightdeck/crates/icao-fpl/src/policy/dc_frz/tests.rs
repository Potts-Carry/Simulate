use super::{DcFrzRoute, DcFrzUse, dc_frz_advisories};
use crate::error::ValidationSeverity;
use crate::icao::{AerodromeLocation, CruisingLevel};
use crate::lifecycle::{FilingAction, FilingState, FilingStatus, apply_lifecycle_action};
use crate::plan::IcaoFlightPlan;
use crate::plan::test_records::{T0, ifr_draft, ifr_filed};
use crate::policy::{FaaFssPolicy, FilingPolicy};

/// KDOV to KPNE, which has nothing to do with Washington.
fn plan(edit: impl FnOnce(&mut IcaoFlightPlan)) -> IcaoFlightPlan {
    let mut plan = ifr_draft().plan;
    edit(&mut plan);
    plan
}

fn place(name: &str) -> Option<AerodromeLocation> {
    Some(AerodromeLocation::parse(name).unwrap())
}

fn crossing(nm: u32) -> DcFrzRoute {
    DcFrzRoute {
        crossing_nm_from_end: Some(nm),
        ..DcFrzRoute::default()
    }
}

const UNMEASURED: DcFrzRoute = DcFrzRoute {
    departs_inside: false,
    arrives_inside: false,
    alternate_inside: false,
    crossing_nm_from_end: None,
    incomplete: false,
};

#[test]
fn every_airport_of_the_zone_is_known_by_name() {
    for name in [
        "KDCA", "KADW", "KDAA", "KVKX", "KCGS", "KW32", "DCA", "ADW", "DAA", "VKX", "CGS", "W32",
    ] {
        for edit in [
            |plan: &mut IcaoFlightPlan, name: &str| plan.departure = place(name),
            |plan: &mut IcaoFlightPlan, name: &str| plan.destination = place(name),
            |plan: &mut IcaoFlightPlan, name: &str| plan.alternate_1 = place(name),
            |plan: &mut IcaoFlightPlan, name: &str| plan.alternate_2 = place(name),
        ] {
            let plan = plan(|plan| edit(plan, name));
            assert_eq!(
                DcFrzUse::of(&plan, UNMEASURED),
                Some(DcFrzUse::Airport),
                "{name}"
            );
        }
    }
    for name in ["KIAD", "KBWI", "KGAI", "KHEF", "KMTN"] {
        let plan = plan(|plan| plan.destination = place(name));
        assert_eq!(DcFrzUse::of(&plan, UNMEASURED), None, "{name}");
    }
}

#[test]
fn an_end_inside_the_zone_counts_without_a_known_name() {
    let private_field = plan(|plan| plan.destination = place("3850N07700W"));
    for route in [
        DcFrzRoute {
            arrives_inside: true,
            ..UNMEASURED
        },
        DcFrzRoute {
            departs_inside: true,
            ..UNMEASURED
        },
        DcFrzRoute {
            alternate_inside: true,
            ..UNMEASURED
        },
    ] {
        assert_eq!(
            DcFrzUse::of(&private_field, route),
            Some(DcFrzUse::Airport),
            "{route:?}"
        );
    }
}

#[test]
fn an_airport_in_the_zone_is_never_overflown() {
    let high = plan(|plan| {
        plan.destination = place("KDCA");
        plan.cruising_level = CruisingLevel::FlightLevel(350);
    });
    assert_eq!(DcFrzUse::of(&high, crossing(0)), Some(DcFrzUse::Airport));
}

#[test]
fn only_a_flight_below_fl180_passes_through() {
    for (level, expected) in [
        (
            CruisingLevel::AltitudeHundredsFt(60),
            Some(DcFrzUse::PassingThrough),
        ),
        (
            CruisingLevel::AltitudeHundredsFt(179),
            Some(DcFrzUse::PassingThrough),
        ),
        (CruisingLevel::Vfr, Some(DcFrzUse::PassingThrough)),
        (CruisingLevel::FlightLevel(180), None),
        (CruisingLevel::FlightLevel(350), None),
    ] {
        let plan = plan(|plan| plan.cruising_level = level);
        assert_eq!(DcFrzUse::of(&plan, crossing(200)), expected, "{level:?}");
    }
}

#[test]
fn a_lower_level_later_in_the_route_counts() {
    let plan = plan(|plan| {
        plan.cruising_level = CruisingLevel::FlightLevel(240);
        plan.route_raw = "ENO/N0140A090 V29 DQO".to_owned();
    });
    assert_eq!(
        DcFrzUse::of(&plan, crossing(200)),
        Some(DcFrzUse::PassingThrough)
    );
}

#[test]
fn a_name_in_the_route_counts_when_nobody_measured_it() {
    let low = plan(|plan| plan.route_raw = "ENO DCA/N0140A060 DQO".to_owned());
    assert_eq!(
        DcFrzUse::of(&low, UNMEASURED),
        Some(DcFrzUse::PassingThrough)
    );
    let high = plan(|plan| {
        plan.route_raw = "ENO DCA DQO".to_owned();
        plan.cruising_level = CruisingLevel::FlightLevel(350);
    });
    assert_eq!(DcFrzUse::of(&high, UNMEASURED), None);
}

#[test]
fn a_climb_or_descent_near_the_zone_is_only_a_warning() {
    let high = plan(|plan| plan.cruising_level = CruisingLevel::FlightLevel(240));
    let codes = |route| {
        dc_frz_advisories(&high, route)
            .into_iter()
            .map(|issue| {
                assert_eq!(issue.severity, ValidationSeverity::Warning);
                issue.code
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(codes(crossing(12)), ["dc_frz_in_climb_or_descent"]);
    assert!(codes(crossing(60)).is_empty());
    let gap = DcFrzRoute {
        incomplete: true,
        ..UNMEASURED
    };
    assert_eq!(codes(gap), ["dc_frz_not_checked"]);
}

#[test]
fn a_flight_into_the_zone_is_not_filed_amended_or_activated_online() {
    let policy = FaaFssPolicy::default();
    let file = FilingAction::File {
        provider_plan_id: "X".to_owned(),
        beacon_code: None,
    };
    let mut draft = ifr_draft();
    assert!(apply_lifecycle_action(&draft, file.clone(), &policy, T0).is_ok());
    draft.plan.destination = place("KCGS");
    let refusal = apply_lifecycle_action(&draft, file.clone(), &policy, T0)
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("703-771-3476"), "{refusal}");

    let filed = ifr_filed();
    let mut proposed = filed.plan.clone();
    proposed.destination = place("KCGS");
    let amend = FilingAction::Amend {
        proposed_plan: Box::new(proposed),
    };
    let refusal = apply_lifecycle_action(&filed, amend, &policy, T0)
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("703-771-3476"), "{refusal}");

    let through = FaaFssPolicy {
        dc_frz: crossing(40),
    };
    let mut vfr = ifr_draft();
    vfr.plan.flight_rules = crate::icao::FlightRules::Vfr;
    let vfr = apply_lifecycle_action(&vfr, file, &policy, T0).unwrap();
    let activate = FilingAction::Activate {
        departure_utc_unix: T0,
    };
    let refusal = apply_lifecycle_action(&vfr, activate.clone(), &through, T0)
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("Route around it"), "{refusal}");
    let active = apply_lifecycle_action(&vfr, activate, &policy, T0).unwrap();
    assert!(
        matches!(active.filing, FilingState::Filed(meta) if meta.status == FilingStatus::Active)
    );
    // A plan that is already with Flight Service must still end there.
    let mut cancelled = vfr;
    cancelled.plan.destination = place("KCGS");
    assert!(apply_lifecycle_action(&cancelled, FilingAction::Cancel, &through, T0).is_ok());
}

#[test]
fn the_zone_is_no_mistake_in_a_field_of_the_form() {
    let plan = plan(|plan| plan.destination = place("KDCA"));
    let policy = FaaFssPolicy::default();
    assert_eq!(policy.validate(&plan, T0), Vec::new());
    assert!(policy.online_refusal(&plan).is_some());
}
