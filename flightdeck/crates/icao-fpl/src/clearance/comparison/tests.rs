//! Element-level differences a UI can show without looking at route text itself.

use crate::clearance::test_clearances::{
    IN_WINDOW, accepted_desk, as_filed, offered_desk, received, rerouted,
};
use crate::clearance::{
    AltitudeComparison, ClearanceField, ClearanceLimit, DepartureClearance, ElementChange,
    FiledPlanComparison, InitialClimb, RouteElement, SidAssignment, SquawkCode,
};
use crate::plan::test_records::v29;
use crate::plan::{AirwayPoints, no_airways};

fn against_filed(clearance: DepartureClearance) -> FiledPlanComparison {
    compared_with(clearance, &no_airways)
}

fn compared_with(clearance: DepartureClearance, airways: &AirwayPoints<'_>) -> FiledPlanComparison {
    offered_desk()
        .apply(received(clearance), IN_WINDOW, airways)
        .unwrap()
        .held()
        .unwrap()
        .against_filed_plan(airways)
}

/// `+ARD` added, `-DQO` removed, bare text unchanged.
fn marked(route: &[RouteElement]) -> String {
    route
        .iter()
        .map(|element| {
            let mark = match element.change {
                ElementChange::Unchanged => "",
                ElementChange::Added => "+",
                ElementChange::Removed => "-",
            };
            format!("{mark}{}", element.text)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn portt4(transition: Option<&str>) -> Option<SidAssignment> {
    Some(SidAssignment {
        name: "PORTT4".to_owned(),
        transition: transition.map(str::to_owned),
    })
}

#[test]
fn as_filed_is_recognised_however_the_route_is_written() {
    for clearance in [
        as_filed(1),
        rerouted(1, "ENO V29 DQO"),
        rerouted(1, "Cleared to KPNE via KDOV DCT ENO V29 DQO DCT KPNE."),
    ] {
        let comparison = against_filed(clearance);
        assert!(comparison.is_as_filed, "{comparison:?}");
        assert_eq!(marked(&comparison.route), "ENO V29 DQO");
        assert_eq!(
            comparison.altitude,
            AltitudeComparison::AsFiled { altitude_ft: 6000 }
        );
    }
}

#[test]
fn a_reroute_marks_only_the_elements_that_differ() {
    let cases = [
        ("ENO V29 DQO V157 ARD", "ENO V29 DQO +V157 +ARD"),
        ("ENO V16 DQO", "ENO -V29 +V16 DQO"),
        ("V29 DQO", "-ENO V29 DQO"),
        ("SBY V1 CYN", "-ENO -V29 -DQO +SBY +V1 +CYN"),
    ];
    for (route, expected) in cases {
        let comparison = against_filed(rerouted(1, route));
        assert!(!comparison.is_as_filed);
        assert_eq!(marked(&comparison.route), expected);
    }
}

#[test]
fn an_assigned_procedure_is_shown_even_when_the_rest_is_as_filed() {
    let with_sid = |transition| DepartureClearance {
        sid: portt4(transition),
        ..as_filed(1)
    };
    let route = |transition| marked(&against_filed(with_sid(transition)).route);
    assert_eq!(route(None), "+PORTT4 ENO V29 DQO");
    assert_eq!(route(Some("DQO")), "-ENO -V29 +PORTT4 DQO");
    assert_eq!(route(Some("SWANN")), "+PORTT4 +SWANN ENO V29 DQO");
    assert!(!against_filed(with_sid(None)).is_as_filed);
}

#[test]
fn a_transition_on_a_filed_airway_joins_it_there() {
    let clearance = |transition| DepartureClearance {
        sid: portt4(Some(transition)),
        ..as_filed(1)
    };
    let route = |transition| marked(&compared_with(clearance(transition), &v29).route);
    assert_eq!(route("BLARE"), "-ENO +PORTT4 +BLARE V29 DQO");
    assert_eq!(route("SWANN"), "+PORTT4 +SWANN ENO V29 DQO");
}

#[test]
fn the_points_of_a_filed_airway_are_as_filed() {
    let spelled = rerouted(1, "ENO BLARE SMYRA DQO");
    let comparison = compared_with(spelled.clone(), &v29);
    assert!(comparison.is_as_filed);
    assert_eq!(marked(&comparison.route), "ENO BLARE SMYRA DQO");
    assert!(!against_filed(spelled).is_as_filed);
    assert!(!compared_with(rerouted(1, "ENO SMYRA DQO"), &v29).is_as_filed);
}

#[test]
fn a_clearance_with_words_not_read_is_never_as_filed() {
    let comparison = against_filed(rerouted(1, "ENO V29 DQO. HOLD EAST OF DQO"));
    assert_eq!(marked(&comparison.route), "ENO V29 DQO");
    assert_eq!(comparison.unread, ["HOLD EAST OF DQO"]);
    assert!(!comparison.is_as_filed);
}

#[test]
fn altitude_and_limit_differences_are_reported() {
    let mut clearance = as_filed(1);
    clearance.expect_altitude = None;
    clearance.clearance_limit = ClearanceLimit::Fix {
        ident: "DQO".to_owned(),
    };
    let comparison = against_filed(clearance.clone());
    assert_eq!(
        comparison.altitude,
        AltitudeComparison::Changed {
            filed_ft: Some(6000),
            cleared_ft: 3000
        }
    );
    assert_eq!(
        comparison.changed_limit,
        Some(ClearanceLimit::Fix {
            ident: "DQO".to_owned()
        })
    );
    assert!(!comparison.is_as_filed);
    clearance.initial_climb = InitialClimb::ClimbViaSid {
        top_altitude_ft: None,
    };
    assert_eq!(
        against_filed(clearance).altitude,
        AltitudeComparison::NotStated
    );
}

#[test]
fn a_revision_lists_every_changed_element_with_both_texts() {
    let mut newer = rerouted(2, "ENO V29 DQO V157 ARD");
    newer.squawk = SquawkCode::new("1175").unwrap();
    newer.release.hold_for_release = true;
    newer.release.void_time_unix = Some(IN_WINDOW + 3600);
    newer.departure_frequency_khz = None;
    let desk = accepted_desk(as_filed(1))
        .after(received(newer), IN_WINDOW)
        .unwrap();
    let diff = desk.held().unwrap().against_previous(&no_airways).unwrap();
    assert_eq!((diff.from_revision, diff.to_revision), (1, 2));
    assert!(diff.was_acknowledged);
    assert!(diff.route_changed);
    assert_eq!(marked(&diff.route), "ENO V29 DQO +V157 +ARD");
    let changes: Vec<_> = diff
        .changes
        .iter()
        .map(|c| (c.field, c.before.as_deref(), c.after.as_deref()))
        .collect();
    assert_eq!(
        changes,
        [
            (ClearanceField::DepartureFrequency, Some("132.425"), None),
            (ClearanceField::Squawk, Some("4271"), Some("1175")),
            (
                ClearanceField::HoldForRelease,
                None,
                Some("Hold for release")
            ),
            // 15:10Z plus one hour.
            (ClearanceField::VoidTime, None, Some("16:10Z")),
        ]
    );
}
