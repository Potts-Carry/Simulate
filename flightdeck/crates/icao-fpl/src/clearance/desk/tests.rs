//! Behaviour of the clearance state machine through its events.

use crate::clearance::test_clearances::{
    IN_WINDOW, accepted_desk, as_filed, offered, offered_desk, received, replanned, rerouted,
};
use crate::clearance::{
    ClearanceAvailability, ClearanceDesk, ClearanceError, ClearanceEvent, ClearanceFlight,
    ClearancePhase, ExpiryReason, IneligibleReason, PlanChange, RequestWindowPolicy, VoiceContact,
};
use crate::icao::{AerodromeLocation, CruisingLevel, FlightRules, Item7AircraftId};
use crate::lifecycle::{FilingAction, apply_lifecycle_action};
use crate::plan::FlightPlanRecord;
use crate::plan::test_records::{DEPARTURE, T0, ifr_draft, ifr_filed};
use crate::policy::FaaFssPolicy;

const OPENS: i64 = DEPARTURE - 1800;
const CLOSES: i64 = DEPARTURE + 6300;

fn failed(retryable: bool) -> ClearanceEvent {
    ClearanceEvent::RequestFailed {
        reason: "No answer from the facility.".to_owned(),
        retryable,
    }
}

fn revision_held(desk: &ClearanceDesk) -> Option<u32> {
    desk.held().map(|held| held.clearance.revision)
}

fn edited(edit: impl FnOnce(&mut FlightPlanRecord)) -> ClearanceEvent {
    let mut record = ifr_filed();
    edit(&mut record);
    replanned(&record)
}

#[test]
fn the_clock_alone_moves_the_desk_through_the_request_window() {
    let desk = offered_desk();
    let too_early = ClearancePhase::TooEarly {
        opens_at_unix: OPENS,
    };
    let ready = ClearancePhase::ReadyToRequest {
        closes_at_unix: CLOSES,
    };
    assert_eq!(desk.phase(OPENS - 1), too_early);
    assert_eq!(desk.phase(OPENS), ready);
    assert_eq!(desk.phase(CLOSES), ready);
    assert_eq!(
        desk.phase(CLOSES + 1),
        ClearancePhase::Expired {
            reason: ExpiryReason::WindowClosed,
            expired_at_unix: CLOSES,
        }
    );
    for (now, allowed) in [
        (OPENS - 1, false),
        (OPENS, true),
        (CLOSES, true),
        (CLOSES + 1, false),
    ] {
        assert_eq!(desk.apply(ClearanceEvent::Requested, now).is_ok(), allowed);
    }
}

#[test]
fn request_receive_and_accept() {
    let requested = offered_desk()
        .apply(ClearanceEvent::Requested, IN_WINDOW)
        .unwrap();
    assert_eq!(
        requested.phase(IN_WINDOW + 5),
        ClearancePhase::Requested {
            requested_at_unix: IN_WINDOW
        }
    );
    assert!(matches!(
        requested.apply(ClearanceEvent::Requested, IN_WINDOW + 5),
        Err(ClearanceError::NotRequestable(_))
    ));
    let desk = requested.apply(received(as_filed(1)), IN_WINDOW).unwrap();
    assert_eq!(desk.phase(IN_WINDOW), ClearancePhase::Received);
    let desk = desk
        .apply(ClearanceEvent::Acknowledged { revision: 1 }, IN_WINDOW + 60)
        .unwrap();
    // A repeated confirmation keeps the time of the first.
    let desk = desk
        .apply(ClearanceEvent::Acknowledged { revision: 1 }, IN_WINDOW + 90)
        .unwrap();
    assert_eq!(
        desk.phase(IN_WINDOW + 90),
        ClearancePhase::Acknowledged {
            acknowledged_at_unix: IN_WINDOW + 60
        }
    );
}

#[test]
fn availability_and_the_plan_decide_whether_a_request_is_possible() {
    let voice = Some(VoiceContact {
        phone: Some("302-555-0100".to_owned()),
        ..VoiceContact::default()
    });
    let availability = |availability| ClearanceEvent::AvailabilityChanged {
        departure: "KDOV".to_owned(),
        availability,
    };
    let phase_after = |event| offered_desk().apply(event, T0).unwrap().phase(IN_WINDOW);
    assert_eq!(
        phase_after(availability(ClearanceAvailability::NotOffered { voice })),
        ClearancePhase::NotOffered
    );
    assert_eq!(
        phase_after(availability(ClearanceAvailability::Unknown { voice: None })),
        ClearancePhase::AvailabilityUnknown
    );
    let not_eligible = |reason| ClearancePhase::NotEligible { reason };
    assert_eq!(
        phase_after(edited(|r| r.plan.flight_rules = FlightRules::Vfr)),
        not_eligible(IneligibleReason::NotIfr)
    );
    assert_eq!(
        phase_after(edited(|r| r.plan.departure = None)),
        not_eligible(IneligibleReason::MissingDeparture)
    );
    assert_eq!(
        phase_after(edited(
            |r| r.plan.departure_schedule.departure_utc_unix = None
        )),
        not_eligible(IneligibleReason::MissingDepartureTime)
    );
}

#[test]
fn only_a_plan_flight_service_holds_can_be_cleared() {
    let not_filed = ClearancePhase::NotEligible {
        reason: IneligibleReason::NotFiled,
    };
    let filed_at_t0 = ifr_filed();
    let cancelled = apply_lifecycle_action(
        &filed_at_t0,
        FilingAction::Cancel,
        &FaaFssPolicy::default(),
        T0,
    )
    .unwrap();
    for unheld in [ifr_draft(), cancelled] {
        let desk = offered_desk().apply(replanned(&unheld), T0).unwrap();
        assert_eq!(desk.phase(IN_WINDOW), not_filed);
        assert!(matches!(
            desk.apply(ClearanceEvent::Requested, IN_WINDOW),
            Err(ClearanceError::NotRequestable(_))
        ));
        let filed = desk.apply(replanned(&filed_at_t0), T0).unwrap();
        assert!(filed.apply(ClearanceEvent::Requested, IN_WINDOW).is_ok());
    }
}

#[test]
fn an_airport_without_the_service_says_so_before_the_plan_is_filed() {
    let desk = ClearanceDesk::new(
        ClearanceFlight::from_record(&ifr_draft()),
        RequestWindowPolicy::default(),
    )
    .apply(
        ClearanceEvent::AvailabilityChanged {
            departure: "KDOV".to_owned(),
            availability: ClearanceAvailability::NotOffered { voice: None },
        },
        T0,
    )
    .unwrap();
    assert_eq!(desk.phase(IN_WINDOW), ClearancePhase::NotOffered);
}

#[test]
fn availability_belongs_to_one_airport() {
    let elsewhere = offered_desk()
        .apply(
            edited(|r| r.plan.departure = Some(AerodromeLocation::parse("KILG").unwrap())),
            T0,
        )
        .unwrap();
    assert_eq!(
        elsewhere.phase(IN_WINDOW),
        ClearancePhase::AvailabilityUnknown
    );
    // The answer about KDOV arrives after the plan moved to KILG.
    let late = elsewhere.apply(offered(), T0).unwrap();
    assert_eq!(late, elsewhere);
}

#[test]
fn a_newer_revision_needs_its_own_acceptance_and_keeps_the_accepted_one_for_comparison() {
    let desk = accepted_desk(as_filed(1))
        .apply(received(rerouted(2, "ENO V29 DQO V157 ARD")), IN_WINDOW)
        .unwrap();
    assert_eq!(
        desk.phase(IN_WINDOW),
        ClearancePhase::Superseded {
            previous_revision: 1
        }
    );
    // Accepting the replaced revision, tapped just before the new one arrived, must not count.
    assert_eq!(
        desk.apply(ClearanceEvent::Acknowledged { revision: 1 }, IN_WINDOW),
        Err(ClearanceError::RevisionNotCurrent {
            acknowledged: 1,
            current: 2
        })
    );
    let desk = desk.apply(received(as_filed(3)), IN_WINDOW).unwrap();
    assert_eq!(
        desk.phase(IN_WINDOW),
        ClearancePhase::Superseded {
            previous_revision: 1
        },
        "revision 2 was never accepted, so revision 1 is still what the pilot briefed"
    );
}

#[test]
fn an_older_revision_never_replaces_a_newer_one() {
    let desk = accepted_desk(as_filed(3));
    assert_eq!(
        desk.apply(received(as_filed(2)), IN_WINDOW),
        Err(ClearanceError::StaleRevision {
            latest: 3,
            received: 2
        })
    );
    assert_eq!(revision_held(&desk), Some(3));
}

#[test]
fn a_repeated_revision_changes_nothing_and_a_contradictory_one_is_refused() {
    let desk = accepted_desk(as_filed(2));
    assert_eq!(
        desk.apply(received(as_filed(2)), IN_WINDOW + 30).unwrap(),
        desk
    );
    assert_eq!(
        desk.apply(received(rerouted(2, "ENO V29 DQO V157 ARD")), IN_WINDOW),
        Err(ClearanceError::ConflictingRevision(2))
    );
}

#[test]
fn a_clearance_for_another_flight_is_refused() {
    let desk = offered_desk();
    let mut other = as_filed(1);
    other.callsign = "N981SK".to_owned();
    assert_eq!(
        desk.apply(received(other), IN_WINDOW),
        Err(ClearanceError::CallsignMismatch {
            expected: "N918SK".to_owned(),
            received: "N981SK".to_owned(),
        })
    );
    let mut other = as_filed(1);
    other.departure = "KILG".to_owned();
    assert_eq!(
        desk.apply(received(other), IN_WINDOW),
        Err(ClearanceError::DepartureMismatch {
            expected: "KDOV".to_owned(),
            received: "KILG".to_owned(),
        })
    );
    let mut lowercase = as_filed(1);
    lowercase.callsign = "n918sk ".to_owned();
    assert!(desk.apply(received(lowercase), IN_WINDOW).is_ok());
}

#[test]
fn editing_the_plan_flags_an_accepted_clearance_until_the_edit_is_undone() {
    let desk = accepted_desk(as_filed(1));
    assert!(desk.plan_changes().is_empty());
    let cases: [(ClearanceEvent, PlanChange); 6] = [
        (
            edited(|r| r.plan.route_raw = "ENO V29 DQO V157 ARD".to_owned()),
            PlanChange::Route,
        ),
        (
            edited(|r| r.plan.cruising_level = CruisingLevel::AltitudeHundredsFt(80)),
            PlanChange::CruiseAltitude,
        ),
        (
            edited(|r| r.plan.destination = Some(AerodromeLocation::parse("KTTN").unwrap())),
            PlanChange::Destination,
        ),
        (
            edited(|r| {
                r.plan.departure_schedule.departure_utc_unix = Some(DEPARTURE + 3600);
            }),
            PlanChange::DepartureTime,
        ),
        (
            edited(|r| r.plan.flight_rules = FlightRules::Vfr),
            PlanChange::FlightRules,
        ),
        (
            edited(|r| {
                r.plan.aircraft_id = Item7AircraftId::Registration("N172SP".to_owned());
            }),
            PlanChange::Callsign,
        ),
    ];
    for (edit, expected) in cases {
        let changed = desk.apply(edit, IN_WINDOW).unwrap();
        assert_eq!(changed.plan_changes(), [expected]);
        assert_eq!(revision_held(&changed), Some(1));
        let undone = changed.apply(replanned(&ifr_filed()), IN_WINDOW).unwrap();
        assert!(undone.plan_changes().is_empty());
    }
}

#[test]
fn an_edit_made_while_waiting_counts_as_a_change_since_the_clearance() {
    let desk = [
        ClearanceEvent::Requested,
        edited(|r| r.plan.route_raw = "ENO V29 DQO V157 ARD".to_owned()),
        received(as_filed(1)),
    ]
    .into_iter()
    .fold(offered_desk(), |desk, event| {
        desk.apply(event, IN_WINDOW).unwrap()
    });
    assert_eq!(desk.plan_changes(), [PlanChange::Route]);
}

#[test]
fn a_changed_plan_may_be_requested_again_and_an_unchanged_one_may_not() {
    let desk = accepted_desk(as_filed(1));
    assert!(matches!(
        desk.apply(ClearanceEvent::Requested, IN_WINDOW),
        Err(ClearanceError::NotRequestable(_))
    ));
    let desk = desk
        .apply(
            edited(|r| r.plan.route_raw = "ENO V29 DQO V157 ARD".to_owned()),
            IN_WINDOW,
        )
        .unwrap()
        .apply(ClearanceEvent::Requested, IN_WINDOW)
        .unwrap();
    assert!(matches!(
        desk.phase(IN_WINDOW),
        ClearancePhase::Requested { .. }
    ));
}

#[test]
fn an_old_revision_stays_out_after_the_callsign_was_changed_and_changed_back() {
    let renamed = edited(|r| {
        r.plan.aircraft_id = Item7AircraftId::Registration("N172SP".to_owned());
    });
    let mut for_renamed = as_filed(1);
    for_renamed.callsign = "N172SP".to_owned();
    let desk = accepted_desk(as_filed(3))
        .apply(renamed, IN_WINDOW)
        .unwrap()
        .apply(received(for_renamed), IN_WINDOW)
        .unwrap();
    assert_eq!(revision_held(&desk), Some(1));
    assert!(desk.held().unwrap().previous.is_none());
    let back = desk.apply(replanned(&ifr_filed()), IN_WINDOW).unwrap();
    assert_eq!(back.plan_changes(), [PlanChange::Callsign]);
    assert_eq!(
        back.apply(received(as_filed(2)), IN_WINDOW),
        Err(ClearanceError::StaleRevision {
            latest: 3,
            received: 2
        })
    );
    assert!(back.apply(received(as_filed(3)), IN_WINDOW).is_ok());
}

#[test]
fn a_void_time_ends_the_clearance() {
    let void = IN_WINDOW + 600;
    let mut clearance = as_filed(1);
    clearance.release.void_time_unix = Some(void);
    let desk = offered_desk()
        .apply(received(clearance), IN_WINDOW)
        .unwrap();
    assert_eq!(desk.phase(void), ClearancePhase::Received);
    assert_eq!(
        desk.phase(void + 1),
        ClearancePhase::Expired {
            reason: ExpiryReason::VoidTimePassed,
            expired_at_unix: void,
        }
    );
    assert_eq!(
        desk.apply(ClearanceEvent::Acknowledged { revision: 1 }, void + 1),
        Err(ClearanceError::Expired)
    );
    assert_eq!(revision_held(&desk), Some(1), "kept for display");
}

#[test]
fn without_a_void_time_a_flow_control_delay_extends_the_clearance() {
    let edct = DEPARTURE + 7200;
    let mut delayed = as_filed(1);
    delayed.release.edct_unix = Some(edct);
    let desk = offered_desk().apply(received(delayed), IN_WINDOW).unwrap();
    assert_eq!(desk.phase(CLOSES + 1), ClearancePhase::Received);
    assert_eq!(desk.phase(edct + 6300), ClearancePhase::Received);
    assert_eq!(
        desk.phase(edct + 6301),
        ClearancePhase::Expired {
            reason: ExpiryReason::WindowClosed,
            expired_at_unix: edct + 6300,
        }
    );
}

#[test]
fn a_failure_answers_only_an_outstanding_request() {
    let desk = offered_desk();
    assert_eq!(
        desk.apply(failed(true), IN_WINDOW),
        Err(ClearanceError::NoRequestPending)
    );
    let requested = desk.apply(ClearanceEvent::Requested, IN_WINDOW).unwrap();
    for retryable in [true, false] {
        let after = requested.apply(failed(retryable), IN_WINDOW).unwrap();
        assert_eq!(
            after.phase(IN_WINDOW),
            ClearancePhase::Failed {
                reason: "No answer from the facility.".to_owned(),
                retryable,
            }
        );
        assert_eq!(
            after.apply(ClearanceEvent::Requested, IN_WINDOW).is_ok(),
            retryable
        );
        // The answer was only late: the clearance still counts.
        let late = after.apply(received(as_filed(1)), IN_WINDOW).unwrap();
        assert_eq!(late.phase(IN_WINDOW), ClearancePhase::Received);
        assert_eq!(
            late.apply(failed(true), IN_WINDOW),
            Err(ClearanceError::NoRequestPending)
        );
    }
}

#[test]
fn an_unanswered_request_ends_with_the_window() {
    let desk = offered_desk()
        .apply(ClearanceEvent::Requested, IN_WINDOW)
        .unwrap();
    assert!(matches!(
        desk.phase(CLOSES),
        ClearancePhase::Requested { .. }
    ));
    assert!(matches!(
        desk.phase(CLOSES + 1),
        ClearancePhase::Expired { .. }
    ));
}

#[test]
fn the_desk_survives_a_serde_round_trip_in_mid_use() {
    let desk = accepted_desk(as_filed(1))
        .apply(received(as_filed(2)), IN_WINDOW)
        .unwrap();
    let json = serde_json::to_string(&desk).unwrap();
    let restored: ClearanceDesk = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, desk);
    assert!(matches!(
        restored.apply(received(as_filed(1)), IN_WINDOW),
        Err(ClearanceError::StaleRevision { .. })
    ));
}

#[test]
fn as_filed_means_the_plan_flight_service_holds() {
    let mut record = ifr_filed();
    record.plan.route_raw = "KDOV SBY V1 KPNE".to_owned();
    let flight = ClearanceFlight::from_record(&record);
    assert_eq!(flight.filed.route, "ENO V29 DQO");
    assert_eq!(
        flight.plan.route, "SBY V1",
        "airports are not route elements"
    );
    let desk = ClearanceDesk::new(flight, RequestWindowPolicy::default());
    assert!(desk.held().is_none());
}
